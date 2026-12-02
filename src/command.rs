pub enum Command {

    /// Loads a JVMTI agent
    LoadJVMTIAgent { path: String, is_absolute_path: bool, options: Option<String> },

    /// Loads a Java agent
    LoadJavaAgent { path: String },

    /// Returns the system properties as `key=value` lines
    Properties,

    /// Returns the agent properties, such as `sun.jvm.args` and the JMX local connector address
    AgentProperties,

    /// Thread dump, same as `jstack`. Newer JDKs also accept `-e` for extended info
    ThreadDump { heap_dump_arg: HeapDumpArg },

    /// Class histogram, same as `jmap -histo`. Live triggers a full GC first
    InspectHeap { arg: InspectHeapArg, output_file: Option<String>, parallel_thread_count: Option<i32> },

    /// Writes an HPROF heap dump
    DumpHeap { output_path: String, arg: InspectHeapArg, gzip_level: GZipLevel },

    /// Sets a flag. Only works for `manageable` flags
    SetFlag { flag_name: String, value: String },

    /// Prints a flag's current value
    PrintFlag { flag_name: String },

    /// Same as sending SIGQUIT: prints a thread dump to the target's stdout. Response is empty
    DataDump,

    /// Runs any diagnostic command (`help` lists them)
    JCMD { command: String },

    /// JDK 24+ only. Asks which attach protocol versions the VM supports
    GetVersion
}

const EMPTY: String = String::new();

impl Command {
    pub fn to_string(&self) -> String {
        match self {
            Command::LoadJVMTIAgent { path, is_absolute_path, options } =>
                self.with_payload(path.to_owned(), is_absolute_path.to_string(), options.to_owned().unwrap_or(EMPTY)),
            Command::DumpHeap { output_path, arg, gzip_level } =>
                self.with_payload(output_path.to_owned(), arg.to_string(), gzip_level.to_string()),
            Command::InspectHeap { arg, output_file, parallel_thread_count } =>
                self.with_payload(
                    arg.to_string(), output_file.to_owned().unwrap_or_default(),
                    parallel_thread_count.map_or_else(|| EMPTY, |t| t.to_string())
                ),

            Command::SetFlag { flag_name, value } => self.with_payload(flag_name.to_owned(), value.to_owned(), EMPTY),

            Command::ThreadDump { heap_dump_arg } => self.with_payload(heap_dump_arg.to_string(), EMPTY, EMPTY),
            Command::LoadJavaAgent { path } => self.with_payload(path.to_owned(), EMPTY, EMPTY),
            Command::PrintFlag { flag_name } => self.with_payload(flag_name.to_owned(), EMPTY, EMPTY),
            Command::JCMD { command } => self.with_payload(command.to_owned(), EMPTY, EMPTY),

            Command::DataDump => self.with_empty_payload(),
            Command::GetVersion => self.with_empty_payload(),
            Command::Properties => self.with_empty_payload(),
            Command::AgentProperties => self.with_empty_payload(),
        }
    }

    pub fn with_empty_payload(&self) -> String {
        self.with_payload(EMPTY, EMPTY, EMPTY)
    }

    pub fn with_payload(&self, arg0: String, arg1: String, arg2: String) -> String {
        let name = self.name();
        format!("1\0{name}\0{arg0}\0{arg1}\0{arg2}\0")
    }

    pub fn name(&self) -> String {
        String::from(match self {
            Command::LoadJVMTIAgent { .. } => "load",
            Command::LoadJavaAgent { .. } => "load",
            Command::Properties => "properties",
            Command::AgentProperties => "agentProperties",
            Command::ThreadDump { .. } => "threaddump",
            Command::InspectHeap { .. } => "inspectheap",
            Command::DumpHeap { .. } => "dumpheap",
            Command::SetFlag { .. } => "setflag",
            Command::PrintFlag { .. } => "printflag",
            Command::DataDump => "datadump",
            Command::JCMD { .. } => "jcmd",
            Command::GetVersion => "getversion"
        })
    }
}

pub enum HeapDumpArg {
    LockInfo, ExtendedInfo
}

impl HeapDumpArg {
    fn to_string(&self) -> String {
        String::from(
            match self {
                HeapDumpArg::LockInfo => "-l",
                HeapDumpArg::ExtendedInfo => "-e"
            }
        )
    }
}

pub enum GZipLevel {
    Uncompressed, One, Two, Three, Four, Five, Six, Seven, Eight, Nine
}

impl GZipLevel {
    pub fn to_string(&self) -> String {
        String::from(
            match self {
                GZipLevel::Uncompressed => "",
                GZipLevel::One => "1",
                GZipLevel::Two => "2",
                GZipLevel::Three => "3",
                GZipLevel::Four => "4",
                GZipLevel::Five => "5",
                GZipLevel::Six => "6",
                GZipLevel::Seven => "7",
                GZipLevel::Eight => "8",
                GZipLevel::Nine => "9"
            }
        )
    }
}

pub enum InspectHeapArg {
    Live, All
}

impl InspectHeapArg {
    pub fn to_string(&self) -> String {
        String::from(match self {
            InspectHeapArg::Live => "-live",
            InspectHeapArg::All => "-all"
        })
    }
}