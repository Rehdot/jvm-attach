extern crate core;

use core::prelude::v1::Ok;
#[cfg(windows)]
use iced_x86::code_asm::*;
use std::error::Error;
#[cfg(windows)]
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    #[cfg(windows)] {

        // Using iced_x86, the following code takes the position-independent
        // x86 assembly provided, assembles it into machine code,
        // then outputs it into a rust-formatted static byte array
        // to be included in the program (src/win/stub.rs)

        // This is so that we don't need a runtime hack to calculate the size of the code
        // we need to allocate & run on the JVM process, for the windows command dispatch.
        // We can simply allocate STUB.len() bytes (src/win/sender.rs, allocate_code)

        let out = PathBuf::from(env::var("OUT_DIR")?);
        println!("cargo:rerun-if-changed=build.rs");

        // CallData struct offsets
        const GET_MODULE: i64 = 0;
        const GET_PROC: i64 = 8;
        const STR_JVM: i64 = 16;
        const STR_ENQ: i64 = 48;
        const PIPE: i64 = 80;
        const ARG0: i64 = 340;
        const ARG1: i64 = 1364;
        const ARG2: i64 = 2388;
        const ARG3: i64 = 3412;

        let mut a = CodeAssembler::new(64)?;
        let (mut found_mod, mut call_enq, mut ret_lbl) =
            (a.create_label(), a.create_label(), a.create_label());

        a.push(rsi)?;
        a.push(rdi)?;
        a.sub(rsp, 0x28)?;
        a.mov(rsi, rcx)?; // rsi = *CallData

        a.lea(rcx, qword_ptr(rsi + STR_JVM))?; // GetModuleHandleA(&str_jvm)
        a.call(qword_ptr(rsi + GET_MODULE))?;
        a.test(rax, rax)?;
        a.jnz(found_mod)?;
        a.mov(eax, 1001u32)?;
        a.jmp(ret_lbl)?;

        a.set_label(&mut found_mod)?;
        a.mov(rdi, rax)?; // libJvm
        a.mov(rcx, rdi)?;
        a.lea(rdx, qword_ptr(rsi + STR_ENQ + 1))?; // GetProcAddress(libJvm, &str_enq[1])
        a.call(qword_ptr(rsi + GET_PROC))?;
        a.test(rax, rax)?;
        a.jnz(call_enq)?;

        a.mov(byte_ptr(rsi + STR_ENQ + 21), 0x40i32)?; // "@20\0"
        a.mov(byte_ptr(rsi + STR_ENQ + 22), 0x32i32)?;
        a.mov(byte_ptr(rsi + STR_ENQ + 23), 0x30i32)?;
        a.mov(byte_ptr(rsi + STR_ENQ + 24), 0x00i32)?;
        a.mov(rcx, rdi)?;
        a.lea(rdx, qword_ptr(rsi + STR_ENQ))?;
        a.call(qword_ptr(rsi + GET_PROC))?;
        a.test(rax, rax)?;
        a.jnz(call_enq)?;
        a.mov(eax, 1002u32)?;
        a.jmp(ret_lbl)?;

        a.set_label(&mut call_enq)?;
        a.lea(rcx, qword_ptr(rsi + ARG0))?;
        a.lea(rdx, qword_ptr(rsi + ARG1))?;
        a.lea(r8, qword_ptr(rsi + ARG2))?;
        a.lea(r9, qword_ptr(rsi + ARG3))?;
        a.lea(r10, qword_ptr(rsi + PIPE))?;
        a.mov(qword_ptr(rsp + 0x20), r10)?; // 5th arg
        a.call(rax)?;

        a.set_label(&mut ret_lbl)?;
        a.add(rsp, 0x28)?;
        a.pop(rdi)?;
        a.pop(rsi)?;
        a.ret()?;

        let bytes = a.assemble(0)?; // RIP=0; blob is position-independent
        let body: String = bytes.iter().map(|b| format!("{b:#04x},")).collect();
        fs::write(out.join("stub.rs"),
                  format!("pub static STUB: [u8; {}] = [{}];", bytes.len(), body))?;
    }
    Ok(())
}