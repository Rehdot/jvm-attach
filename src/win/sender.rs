use crate::sender::JvmReturn;
use std::io;
use std::io::{Read, Write};
use std::time::Duration;
use winpipe::WinStream;

const PIPE_NAME: &str = r"\\.\pipe\jvm-attach-rs";

pub fn send_command(pid: u32, command: &str) -> io::Result<JvmReturn> {

    // TODO: tell the JVM process to open the pipe

    let mut stream = WinStream::connect(PIPE_NAME)?;
    let duration = Some(Duration::from_secs(5));
    stream.set_write_timeout(duration)?;
    stream.set_read_timeout(duration)?;

    stream.write_all(command.as_bytes())?;
    stream.flush()?;

    let mut response = String::new();
    stream.read_to_string(&mut response)?;

    Ok(JvmReturn::from(response))
}