use crate::command::Command;
#[cfg(unix)]
use crate::posix::sender as platform_sender;
#[cfg(windows)]
use crate::win::sender as platform_sender;
use std::io::Result;

pub fn send_command(pid: u32, command: Command) -> Result<JvmReturn> {
    send_command_str(pid, command.to_string().as_str())
}

pub fn send_command_str(pid: u32, command: &str) -> Result<JvmReturn> {
    platform_sender::send_command(pid, command)
}

pub struct JvmReturn {
    pub return_code: i32,
    pub output_message: Option<String>
}

impl JvmReturn {

    pub fn from(returned_str: String) -> Self {
        let split = returned_str.split_once("\n")
            .expect("The JVM returned the wrong string format!");

        let output_message = if !split.1.is_empty() {
            Some(String::from(split.1))
        } else {
            None
        };

        Self {
            return_code: split.0.parse().unwrap(),
            output_message
        }
    }

}
