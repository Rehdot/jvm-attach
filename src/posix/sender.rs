use crate::sender::JvmReturn;
use std::io;
use crate::command::Command;

pub fn send_command(pid: u32, command: Command) -> io::Result<JvmReturn> {
    send_command_str(pid, command.to_string().as_str())
}

pub fn send_command_str(pid: u32, command: &str) -> io::Result<JvmReturn> {
    todo!()
}
