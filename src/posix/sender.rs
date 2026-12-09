use crate::command::Command;
use crate::sender::JvmReturn;
use std::error::Error;

pub fn send_command(pid: u32, command: Command) -> Result<JvmReturn, Box<dyn Error>> {
    todo!()
}
