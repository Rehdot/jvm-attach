use crate::command::{Command, V1_MAX_ARG_LEN};
use crate::sender::JvmReturn;
use nix::sys::signal::{kill, Signal};
use nix::unistd::Pid;
use std::error::Error;
use std::fs::{remove_file, File};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

pub fn send_command(pid: u32, command: Command) -> Result<JvmReturn, Box<dyn Error>> {
    ensure_listener(pid)?;

    let mut socket = UnixStream::connect(socket_path(pid))?;

    socket.write_all(b"1\0")?;
    socket.write_all(command.name().as_bytes())?;
    socket.write_all(b"\0")?;
    for arg in command.val_args(Some(V1_MAX_ARG_LEN))? {
        socket.write_all((&arg).as_bytes())?;
        socket.write_all(b"\0")?;
    }

    let mut response = String::new();
    socket.read_to_string(&mut response)?;
    JvmReturn::from_response(&response)
}

fn ensure_listener(pid: u32) -> Result<(), Box<dyn Error>> {
    if Path::new(&socket_path(pid)).exists() {
        return Ok(());
    }

    let trigger = format!("/tmp/.attach_pid{pid}");
    File::create(&trigger)?;

    kill(Pid::from_raw(pid as i32), Signal::SIGQUIT)?;

    let mut delay = Duration::from_millis(20);
    let mut waited = Duration::ZERO;
    let timeout = Duration::from_millis(6000);

    let result = loop {
        sleep(delay);
        waited += delay;

        if Path::new(&socket_path(pid)).exists() {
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

fn socket_path(pid: u32) -> String {
    format!("/tmp/.java_pid{pid}")
}
