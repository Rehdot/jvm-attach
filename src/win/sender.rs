use std::any::Any;
use crate::command::Command;
use crate::sender::JvmReturn;
use crate::win::call_data::CallData;
use crate::win::stub::STUB;
use std::error::Error;
use std::ffi::{c_char, c_void};
use std::mem::{transmute, MaybeUninit};
use std::os::windows::raw::HANDLE;
use std::ptr;
use windows_sys::core::{BOOL, PCSTR};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_PIPE_CONNECTED, FALSE, INVALID_HANDLE_VALUE, LUID, TRUE};
use windows_sys::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorA, SDDL_REVISION_1};
use windows_sys::Win32::Security::{AdjustTokenPrivileges, ImpersonateSelf, LookupPrivilegeValueA, SecurityImpersonation, LUID_AND_ATTRIBUTES, SECURITY_ATTRIBUTES, SE_DEBUG_NAME, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES};
use windows_sys::Win32::Storage::FileSystem::{ReadFile, PIPE_ACCESS_INBOUND};
use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
use windows_sys::Win32::System::Memory::{VirtualAllocEx, VirtualFreeEx, MEM_COMMIT, MEM_RELEASE, PAGE_EXECUTE_READWRITE, PAGE_READWRITE};
use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeA, NMPWAIT_USE_DEFAULT_WAIT, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_WAIT};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::{CreateRemoteThread, GetCurrentProcess, GetCurrentThread, GetExitCodeThread, IsWow64Process, OpenProcess, OpenThreadToken, WaitForSingleObject, INFINITE, LPTHREAD_START_ROUTINE, PROCESS_ALL_ACCESS};

pub fn send_command(pid: u32, command: Command) -> Result<JvmReturn, Box<dyn Error>> {
    let pipe_name = next_pipe_name();
    let pipe = create_pipe(&pipe_name)?;
    inject_thread(pid, &pipe_name, &to_win_args(command))?;
    let result = read_response(pipe);
    unsafe { CloseHandle(pipe); }
    result
}

fn read_response(pipe: HANDLE) -> Result<JvmReturn, Box<dyn Error>> {
    unsafe {
        if ConnectNamedPipe(pipe, ptr::null_mut()) == FALSE {
            if GetLastError() != ERROR_PIPE_CONNECTED {
                return Err(format!("Failed to connect to the pipe! {}", GetLastError()).into());
            }
        }

        let mut buf = [0u8; 8192];
        let mut response = Vec::new();

        loop {
            let mut bytes_read: u32 = 0;
            let ok = ReadFile(
                pipe, buf.as_mut_ptr().cast(), buf.len() as u32,
                &mut bytes_read, ptr::null_mut()
            );

            if ok == FALSE {
                let err = GetLastError();
                if err == ERROR_BROKEN_PIPE { break; } // treat JVM closing its end as EOF
                return Err(format!("Error reading response! {err}").into());
            }
            if bytes_read == 0 { break; }

            response.extend_from_slice(&buf[..bytes_read as usize])
        }

        JvmReturn::from_response(str::from_utf8(&response)?)
    }
}

fn create_pipe(pipe_name: &str) -> Result<HANDLE, Box<dyn Error>> {
    let mut security = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: ptr::null_mut(),
        bInheritHandle: 0,
    };

    unsafe {
        let ok = ConvertStringSecurityDescriptorToSecurityDescriptorA(
            "D:(A;;GRGW;;;WD)\0".as_ptr(), SDDL_REVISION_1,
            &mut security.lpSecurityDescriptor, ptr::null_mut()
        );

        if ok == FALSE {
            return Err(format!("Failed to convert security descriptor! {}", GetLastError()).into());
        }

        let handle = CreateNamedPipeA(
            pipe_name.as_ptr(), PIPE_ACCESS_INBOUND,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
            1, 4096, 8192, NMPWAIT_USE_DEFAULT_WAIT, &raw mut security
        );

        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return Err(format!("Failed to create a named pipe! {}", GetLastError()).into());
        }

        Ok(handle)
    }
}

fn to_win_args(command: Command) -> [[c_char; 1024]; 4] {
    let args = command.args();
    [
        command.name(), &args[0], &args[1], &args[2]
    ].map(to_c_buf_str)
}

fn inject_thread(pid: u32, pipe_name: &str, args: &[[c_char; 1024]; 4]) -> Result<(), Box<dyn Error>> {
    unsafe {
        let mut h_process = OpenProcess(PROCESS_ALL_ACCESS, FALSE, pid);

        if h_process.is_null() && GetLastError() == ERROR_ACCESS_DENIED {
            if !enable_debug_privileges() {
                return Err(format!("Not enough privileges. {}", GetLastError()).into())
            }
            h_process = OpenProcess(PROCESS_ALL_ACCESS, FALSE, pid);
        }

        if h_process.is_null() {
            return Err(format!("Could not open process. {}", GetLastError()).into())
        }

        if !check_bitness(h_process) {
            CloseHandle(h_process);
            return Err(format!("Wrong target/application bitness. {}", GetLastError()).into())
        }

        let code = allocate_code(h_process);
        let data = if code.is_some() { Some(allocate_data(h_process, pipe_name, args)) } else { None };

        if data.is_none() || data.is_some_and(|ptr| ptr.is_null()) {
            return Err(format!("Could not allocate memory in target process. {}", GetLastError()).into())
        }

        let data = data.unwrap();
        let h_thread = CreateRemoteThread(h_process, ptr::null(), 0, code, data, 0, ptr::null_mut());

        let free_and_close = || {
            let code = code.unwrap();
            VirtualFreeEx(h_process, (code as *mut fn(*mut c_void) -> u32).cast(), 0, MEM_RELEASE);
            VirtualFreeEx(h_process, data, 0, MEM_RELEASE);
            CloseHandle(h_process);
        };

        if h_thread.is_null() {
            free_and_close();
            return Err(format!("Could not create remote thread. {}", GetLastError()).into())
        }

        println!("Connected to remote process");
        WaitForSingleObject(h_thread, INFINITE);
        let mut exit_code = MaybeUninit::<u32>::uninit();

        GetExitCodeThread(h_thread, exit_code.as_mut_ptr());
        CloseHandle(h_thread);

        if exit_code.assume_init() != 0 {
            free_and_close();
            return Err(format!("Attach is not supported by the target process. {}", GetLastError()).into())
        }

        free_and_close();
        Ok(())
    }
}

fn allocate_data(h_process: HANDLE, pipe_name: &str, args: &[[c_char; 1024]; 4]) -> *mut c_void {
    let mut data = CallData {
        get_module_handle_a: GetModuleHandleA,
        get_proc_address: GetProcAddress,
        str_jvm: to_c_buf(b"jvm"),
        str_enqueue: to_c_buf(b"_JVM_EnqueueOperation"),
        pipe_name: to_c_buf(pipe_name.as_bytes()),
        args: *args
    };

    unsafe {
        let remote_data = VirtualAllocEx(
            h_process, ptr::null(), size_of::<CallData>(),
            MEM_COMMIT, PAGE_READWRITE
        );

        if !remote_data.is_null() {
            WriteProcessMemory(
                h_process, remote_data, (&raw mut data).cast(),
                size_of_val(&data), ptr::null_mut()
            );
        }
        remote_data
    }
}

const fn to_c_buf_str<const N: usize>(string: &str) -> [c_char; N] {
    to_c_buf(string.as_bytes())
}

const fn to_c_buf<const N: usize>(bytes: &[u8]) -> [c_char; N] {
    let mut buf = [0; N];
    let mut i = 0;
    while i < bytes.len() && i < N {
        buf[i] = bytes[i] as c_char;
        i += 1;
    }
    buf
}

fn allocate_code(h_process: HANDLE) -> LPTHREAD_START_ROUTINE {
    let code_size = STUB.len();

    unsafe {
        let code_ptr = VirtualAllocEx(
            h_process, ptr::null_mut(), code_size,
            MEM_COMMIT, PAGE_EXECUTE_READWRITE
        );

        if !code_ptr.is_null() {
            WriteProcessMemory(
                h_process, code_ptr, STUB.as_ptr().cast(),
                code_size, ptr::null_mut()
            );
        }
        transmute(code_ptr)
    }
}

fn next_pipe_name() -> String {
    unsafe {
        format!(r"\\.\pipe\jvm-attach-rs{}{}", GetTickCount(), "\0")
    }
}

fn check_bitness(h_process: HANDLE) -> bool {
    let mut target_wow_64 = MaybeUninit::<BOOL>::new(FALSE);

    unsafe {
        if cfg!(target_pointer_width = "64") {
            if IsWow64Process(h_process, target_wow_64.as_mut_ptr()) == TRUE
                && target_wow_64.assume_init() == TRUE {
                eprintln!("Cannot attach 64-bit process to 32-bit JVM!");
                return false;
            }
            true
        } else if cfg!(target_pointer_width = "32") {
            let mut this_wow_64 = MaybeUninit::<BOOL>::new(FALSE);

            if IsWow64Process(GetCurrentProcess(), this_wow_64.as_mut_ptr()) == TRUE
                && IsWow64Process(h_process, target_wow_64.as_mut_ptr()) == TRUE {
                if this_wow_64.assume_init() != target_wow_64.assume_init() {
                    eprintln!("Cannot attach 32-bit process to 64-bit JVM!");
                    return false;
                }
            }
            true
        } else {
            true
        }
    }
}

fn enable_debug_privileges() -> bool {
    unsafe {
        let mut h_token = MaybeUninit::<HANDLE>::uninit();

        if !thread_token_check(h_token.as_mut_ptr()) {
            if ImpersonateSelf(SecurityImpersonation) == FALSE
                || !thread_token_check(h_token.as_mut_ptr()) {
                return false;
            }
        }

        let mut luid = MaybeUninit::<LUID>::uninit();
        if LookupPrivilegeValueA(
            ptr::null(), SE_DEBUG_NAME as PCSTR,
            luid.as_mut_ptr()
        ) == FALSE {
            return false;
        }

        let tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [
                LUID_AND_ATTRIBUTES {
                    Luid: luid.assume_init(),
                    Attributes: SE_PRIVILEGE_ENABLED,
                }
            ],
        };

        let h_token_handle = h_token.assume_init();
        let success = AdjustTokenPrivileges(
            h_token_handle, FALSE, &tp, size_of_val(&tp) as u32,
            ptr::null_mut(), ptr::null_mut()
        );

        CloseHandle(h_token_handle);

        success == TRUE
    }
}

fn thread_token_check(h_token: *mut HANDLE) -> bool {
    unsafe {
        OpenThreadToken(GetCurrentThread(), TOKEN_ADJUST_PRIVILEGES, FALSE, h_token) == TRUE
    }
}