use crate::sender::JvmReturn;
use std::io;
use crate::command::Command;

pub fn send_command(pid: u32, command: &str) -> io::Result<JvmReturn> {
    todo!()
}
