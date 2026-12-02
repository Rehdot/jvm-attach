use crate::command::Command;
#[cfg(unix)]
use crate::posix::attach as platform_attacher;
#[cfg(windows)]
use crate::win::attach as platform_attacher;
use std::io::Result;

pub fn attach(pid: u32, path: &str) -> Result<JvmReturn> {
    let command = Command::LoadJvmtiAgent {
        path: String::from(path), is_absolute_path: false, options: None
    };
    send_command(pid, command)
}

pub fn send_command(pid: u32, command: Command) -> Result<JvmReturn> {
    platform_attacher::send_command(pid, command)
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
