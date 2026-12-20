use crate::command::Command;
use crate::posix::hotspot_sender;
use crate::sender::JvmReturn;
use std::error::Error;
use std::path::Path;

pub fn send_command(pid: u32, command: Command) -> Result<JvmReturn, Box<dyn Error>> {
    if is_openj9(pid) {
        return Err("OpenJ9 operations are not supported yet!".into());
    }

    hotspot_sender::send_command(pid, command)
}

fn is_openj9(pid: u32) -> bool {
    Path::new(
        &format!("/tmp/.com_ibm_tools_attach/{pid}/attachInfo")
    ).exists()
}