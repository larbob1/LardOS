//! Inert development entry point. No agents, subprocesses or network calls.
#![forbid(unsafe_code)]

use lardos_core::BootstrapStatus;
use std::{env, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    match (args.next(), args.next()) {
        (None, None) => {
            println!("{}", BootstrapStatus.report());
            ExitCode::SUCCESS
        }
        (Some(arg), None) if arg == "--status" => {
            println!("{}", BootstrapStatus.report());
            ExitCode::SUCCESS
        }
        (Some(arg), None) if arg == "--version" => {
            println!("lardos-controller {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        (Some(arg), None) if arg == "--help" || arg == "-h" => {
            println!("Usage: lardos-controller [--status | --version | --help]");
            println!("Development bootstrap only; workload execution is not implemented.");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("Unsupported arguments. No operation performed. See --help.");
            ExitCode::from(2)
        }
    }
}
