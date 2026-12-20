use crate::command::{Command, V1_MAX_ARG_LEN};
use crate::sender::JvmReturn;
use nix::sys::signal::{kill, Signal};
use nix::unistd::Pid;
use std::error::Error;
use std::fs::{remove_file, File};
use std::io::{Read, Write};
use std::io::ErrorKind::ConnectionRefused;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

pub fn send_command(pid: u32, command: Command) -> Result<JvmReturn, Box<dyn Error>> {
    ensure_listener(pid)?;

    let path = socket_path(pid);
    let mut socket = match UnixStream::connect(&path) {
        Ok(socket) => socket,
        Err(error) if error.kind() == ConnectionRefused => {
            // stale socket file left by a dead JVM that had the same pid;
            // delete the file and try again
            remove_file(&path)?;
            ensure_listener(pid)?;
            UnixStream::connect(&path)?
        }
        Err(error) => return Err(error.into()),
    };

    send_socket(&mut socket, command)
}

fn send_socket(socket: &mut UnixStream, command: Command) -> Result<JvmReturn, Box<dyn Error>> {
    socket.set_read_timeout(Some(Duration::from_secs(90)))?;

    socket.write_all(b"1\0")?;
    socket.write_all(command.name().as_bytes())?;
    socket.write_all(b"\0")?;
    for arg in command.val_args(Some(V1_MAX_ARG_LEN))? {
        socket.write_all(arg.as_bytes())?;
        socket.write_all(b"\0")?;
    }

    let mut response = Vec::new();
    socket.read_to_end(&mut response)?;
    JvmReturn::from_response(&String::from_utf8_lossy(&response))
}

fn ensure_listener(pid: u32) -> Result<(), Box<dyn Error>> {
    if Path::new(&socket_path(pid)).exists() {
        return Ok(());
    }

    let trigger = trigger_path(pid);
    File::create(&trigger)?;

    kill(Pid::from_raw(pid as i32), Signal::SIGQUIT)?;

    let mut delay = Duration::from_millis(20);
    let mut waited = Duration::ZERO;
    let timeout = Duration::from_millis(6000);
    let socket_path = socket_path(pid);

    let result = loop {
        sleep(delay);
        waited += delay;

        if Path::new(&socket_path).exists() {
            break Ok(());
        }
        if waited > timeout {
            break Err("Command mechanism timed out".into());
        }
        if kill(Pid::from_raw(pid as i32), None).is_err() {
            break Err("Target process exited".into());
        }

        delay = (delay + Duration::from_millis(20)).min(Duration::from_millis(500));
    };

    let _ = remove_file(&trigger);
    result
}

fn trigger_path(pid: u32) -> String {
    let tmp = tmp_dir();
    format!("{tmp}/.attach_pid{pid}")
}

fn socket_path(pid: u32) -> String {
    let tmp = tmp_dir();
    format!("{tmp}/.java_pid{pid}")
}

#[cfg(target_os = "macos")]
fn tmp_dir() -> String {
    // on macOS, HotSpot uses confstr(_CS_DARWIN_USER_TEMP_DIR)
    let mut buf = [0u8; 1024];
    let size = unsafe {
        libc::confstr(
            libc::_CS_DARWIN_USER_TEMP_DIR,
            buf.as_mut_ptr().cast(),
            buf.len()
        )
    };
    if size > 0 && size <= buf.len() {
        String::from_utf8_lossy(&buf[..size - 1])
            .trim_end_matches('/').to_string()
    } else {
        "/tmp".into()
    }
}
#[cfg(not(target_os = "macos"))]
fn tmp_dir() -> String { "/tmp".into() }