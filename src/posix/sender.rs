use std::env::temp_dir;
use crate::command::Command;
use crate::sender::{to_c_buf, to_c_buf_str, JvmReturn};
use std::error::Error;
use std::ffi::c_char;
use std::mem::MaybeUninit;
use libc::{snprintf, sockaddr_un, stat};

const MAX_PATH: usize = 1024;

pub fn send_command(pid: u32, command: Command) -> Result<JvmReturn, Box<dyn Error>> {
    todo!()
}

fn is_openj9(pid: u32) -> Result<bool, Box<dyn Error>> {
    let dir = temp_dir();
    let temp_path = dir.as_path().to_str().unwrap();
    let path = format!("{temp_path}/.com_ibm_tools_attach/{pid}/attachInfo");
    let c_buf = to_c_buf_str::<MAX_PATH>(&path);
    let mut un_stat: MaybeUninit<stat> = MaybeUninit::uninit();

    unsafe {
        Ok(stat(c_buf.as_ptr(), un_stat.as_mut_ptr()) == 0)
    }
}