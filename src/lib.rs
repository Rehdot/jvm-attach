extern crate core;

mod sender;
mod win;
mod posix;
mod command;

pub use command::{Command, CommandError, Liveness, GzipLevel, V1_MAX_ARG_LEN};
pub use sender::{send_command, JvmReturn};