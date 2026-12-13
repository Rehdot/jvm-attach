use crate::command::Command;
#[cfg(unix)]
use crate::posix::sender as platform_sender;
#[cfg(windows)]
use crate::win::sender as platform_sender;
use std::error::Error;

pub fn send_command(pid: u32, command: Command) -> Result<JvmReturn, Box<dyn Error>> {
    platform_sender::send_command(pid, command)
}

pub struct JvmReturn {
    pub return_code: i32,
    pub output_message: Option<String>
}

impl JvmReturn {

    pub fn from_response(response: &str) -> Result<Self, Box<dyn Error>> {
        match response.split_once("\n") {
            None => Err("The JVM returned the wrong string format!".into()),
            Some(split) => {
                Ok(Self {
                    return_code: split.0.parse()?,
                    output_message: (!split.1.is_empty()).then(|| String::from(split.1))
                })
            }
        }
    }

}
