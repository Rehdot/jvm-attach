use std::ffi::c_char;
use windows_sys::core::PCSTR;
use windows_sys::Win32::Foundation::{FARPROC, HMODULE};
use crate::command::V1_MAX_ARG_LEN;

pub type FnGetModuleHandleA = unsafe extern "system" fn(PCSTR) -> HMODULE;
pub type FnGetProcAddress  = unsafe extern "system" fn(HMODULE, PCSTR) -> FARPROC;

pub const MAX_PATH: usize = 260;

#[repr(C)]
pub struct CallData {
    pub get_module_handle_a: FnGetModuleHandleA,
    pub get_proc_address: FnGetProcAddress,
    pub str_jvm: [c_char;32],
    pub str_enqueue: [c_char;32],
    pub pipe_name: [c_char;MAX_PATH],
    pub args: [[c_char;V1_MAX_ARG_LEN];4]
}
