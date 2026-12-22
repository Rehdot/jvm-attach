use crate::sender::{send_command, JvmReturn};
use std::borrow::Cow;
use std::error::Error;
use std::fmt;
use serde::{Deserialize, Serialize};

/// Per-argument limit in attach protocol v1 (HotSpot `arg_length_max`).
pub const V1_MAX_ARG_LEN: usize = 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Command {
    /// Loads a JVMTI agent library and calls its `Agent_OnAttach`.
    LoadJvmtiAgent {
        path: String,
        is_absolute_path: bool,
        options: Option<String>,
    },

    /// Loads a Java agent jar via the built-in `instrument` library.
    LoadJavaAgent { path: String, options: Option<String> },

    /// Returns the system properties as `key=value` lines.
    Properties,

    /// Returns the agent properties, such as `sun.jvm.args` and the JMX local connector address.
    AgentProperties,

    /// Thread dump, same as `jstack`.
    /// Note: older JDKs only recognize an exact `-l`; test the combined form on old targets.
    ThreadDump { locks: bool, extended: bool },

    /// Class histogram, same as `jmap -histo`. `Liveness::Live` triggers a full GC first.
    /// `output_file: None` returns the histogram in the response.
    InspectHeap {
        liveness: Liveness,
        output_file: Option<String>,
        parallel_threads: Option<u32>,
    },

    /// Writes an HPROF heap dump. The path is resolved relative to the *target's* working directory.
    DumpHeap {
        output_path: String,
        liveness: Liveness,
        gzip: Option<GzipLevel>,
    },

    /// Sets a flag. Only works for `manageable` flags
    SetFlag { flag_name: String, value: String },

    /// Prints a flag's current value
    PrintFlag { flag_name: String },

    /// Same as sending SIGQUIT: prints a thread dump to the target's stdout. Response is empty
    DataDump,

    /// Runs any diagnostic command (`help` lists them)
    Jcmd { command: String },

    /// JDK 24+ only. Asks which attach protocol versions the VM supports
    GetVersion
}

impl Command {
    pub fn name(&self) -> &'static str {
        match self {
            Command::LoadJvmtiAgent { .. } | Command::LoadJavaAgent { .. } => "load",
            Command::Properties => "properties",
            Command::AgentProperties => "agentProperties",
            Command::ThreadDump { .. } => "threaddump",
            Command::InspectHeap { .. } => "inspectheap",
            Command::DumpHeap { .. } => "dumpheap",
            Command::SetFlag { .. } => "setflag",
            Command::PrintFlag { .. } => "printflag",
            Command::DataDump => "datadump",
            Command::Jcmd { .. } => "jcmd",
            Command::GetVersion => "getversion",
        }
    }

    /// The three positional arguments, unvalidated. Unused slots are empty.
    pub fn unval_args(&self) -> [Cow<'_, str>; 3] {
        use Cow::{Borrowed as B, Owned as O};
        const E: Cow<'static, str> = B("");

        match self {
            Command::LoadJvmtiAgent { path, is_absolute_path, options } => [
                B(path),
                B(if *is_absolute_path { "true" } else { "false" }),
                B(options.as_deref().unwrap_or("")),
            ],
            Command::LoadJavaAgent { path, options } => [
                B("instrument"),
                B("false"),
                match options {
                    Some(opts) => O(format!("{path}={opts}")),
                    None => B(path),
                },
            ],
            Command::ThreadDump { locks, extended } => [
                B(match (locks, extended) {
                    (false, false) => "",
                    (true, false) => "-l",
                    (false, true) => "-e",
                    (true, true) => "-l -e",
                }),
                E,
                E,
            ],
            Command::InspectHeap { liveness, output_file, parallel_threads } => [
                B(liveness.as_str()),
                B(output_file.as_deref().unwrap_or("")),
                parallel_threads.map_or(E, |n| O(n.to_string())),
            ],
            Command::DumpHeap { output_path, liveness, gzip } => [
                B(output_path),
                B(liveness.as_str()),
                gzip.map_or(E, |g| O(g.get().to_string())),
            ],
            Command::SetFlag { flag_name, value } => [B(flag_name), B(value), E],
            Command::PrintFlag { flag_name } => [B(flag_name), E, E],
            Command::Jcmd { command } => [B(command), E, E],
            Command::Properties
            | Command::AgentProperties
            | Command::DataDump
            | Command::GetVersion => [E, E, E],
        }
    }

    /// The arguments, checked for embedded NULs and (if `max_len` is set) length.
    /// Pass `Some(V1_MAX_ARG_LEN)` for protocol v1.
    pub fn val_args(&self, max_len: Option<usize>) -> Result<[Cow<'_, str>; 3], CommandError> {
        let args = self.unval_args();
        for (index, arg) in args.iter().enumerate() {
            if arg.contains('\0') {
                return Err(CommandError::NulInArg { index });
            }
            if let Some(max) = max_len {
                if arg.len() > max {
                    return Err(CommandError::ArgTooLong { index, len: arg.len(), max });
                }
            }
        }
        Ok(args)
    }

    /// Send this command to the target JVM process
    pub fn send(self, pid: u32) -> Result<JvmReturn, Box<dyn Error>> {
        send_command(pid, self)
    }
}

impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())?;
        for arg in self.unval_args().iter().filter(|a| !a.is_empty()) {
            write!(f, " {arg}")?;
        }
        Ok(())
    }
}

/// POSIX socket framing, protocol v1: `1\0<name>\0<arg0>\0<arg1>\0<arg2>\0`.
pub fn frame_posix_v1(cmd: &Command) -> Result<Vec<u8>, CommandError> {
    let [a0, a1, a2] = cmd.val_args(Some(V1_MAX_ARG_LEN))?;
    Ok(format!("1\0{}\0{a0}\0{a1}\0{a2}\0", cmd.name()).into_bytes())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Liveness {
    Live,
    All,
}

impl Liveness {
    pub fn as_str(self) -> &'static str {
        match self {
            Liveness::Live => "-live",
            Liveness::All => "-all",
        }
    }
}

impl fmt::Display for Liveness {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Gzip compression level for heap dumps, always in `1..=9`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GzipLevel(u8);

impl GzipLevel {
    pub fn new(level: u8) -> Option<Self> {
        (1..=9).contains(&level).then_some(Self(level))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    NulInArg { index: usize },
    ArgTooLong { index: usize, len: usize, max: usize },
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::NulInArg { index } => {
                write!(f, "argument {index} contains a NUL byte")
            }
            CommandError::ArgTooLong { index, len, max } => {
                write!(f, "argument {index} is {len} bytes (max {max})")
            }
        }
    }
}

impl std::error::Error for CommandError {}