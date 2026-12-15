//! Inert development entry point; only a fixed read-only subprocess probe is supported.
#![forbid(unsafe_code)]

#[cfg(unix)]
mod private_probe;

use lardos_controller::Controller;
use lardos_core::{
    lifecycle::Mode,
    protocol::{Operation, Request, VERSION},
    wire, BootstrapStatus,
};
use std::{env, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    match (args.next(), args.next()) {
        (None, None) => print_status(),
        (Some(arg), None) if arg == "--status" => print_status(),
        #[cfg(unix)]
        (Some(arg), None) if arg == "--serve-private-status" => serve_private_status(),
        #[cfg(unix)]
        (Some(arg), None) if arg == "--probe-private-status" => probe_private_status(),
        (Some(arg), None) if arg == "--version" => {
            println!("lardos-controller {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        (Some(arg), None) if arg == "--help" || arg == "-h" => {
            println!("Usage: lardos-controller [--status | --version | --help]");
            println!("Development bootstrap only; workload execution is not implemented.");
            #[cfg(unix)]
            println!(
                "Experimental --serve-private-status requires an inherited private Unix socket."
            );
            #[cfg(unix)]
            println!("Run --probe-private-status for a read-only subprocess communication check.");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("Unsupported arguments. No operation performed. See --help.");
            ExitCode::from(2)
        }
    }
}

fn print_status() -> ExitCode {
    let mut controller = Controller::default();
    let frame = wire::encode(Request {
        version: VERSION,
        id: 1,
        operation: Operation::Status,
    });
    if controller.submit_status_frame(&frame).is_ok() {
        if let Some(reply) = controller.next_status() {
            if reply.version == VERSION
                && reply.id == 1
                && reply.mode == Mode::Initializing
                && !reply.execution_enabled
                && !reply.live_providers_enabled
            {
                println!("{}", BootstrapStatus.report());
                return ExitCode::SUCCESS;
            }
        }
    }
    eprintln!("Controller status unavailable. No operation performed.");
    ExitCode::FAILURE
}

/// Explicit development-only subprocess entry. Never opens a listener or
/// accepts a pathname. Standard input must be a connected unnamed Unix socket.
#[cfg(unix)]
fn serve_private_status() -> ExitCode {
    use lardos_controller::private_channel::serve_private_status_session;
    use std::{io, os::fd::AsFd, os::unix::net::UnixStream};

    let stdin = io::stdin();
    let result = stdin
        .as_fd()
        .try_clone_to_owned()
        .map(UnixStream::from)
        .map_err(lardos_controller::private_channel::SessionError::from)
        .and_then(serve_private_status_session);
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Private status session closed: {error:?}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(unix)]
fn probe_private_status() -> ExitCode {
    match private_probe::run() {
        Ok(()) => {
            println!("private_status_probe=ok; replies=2; child_exit=success");
            println!("{}", BootstrapStatus.report());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Private status probe failed: {:?}: {error}", error.kind());
            ExitCode::FAILURE
        }
    }
}
