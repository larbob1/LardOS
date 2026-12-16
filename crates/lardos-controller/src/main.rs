//! Read-only development entry point for controller and storage diagnostics.
#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
mod private_probe;

#[cfg(target_os = "linux")]
use lardos_controller::storage_probe;
use lardos_controller::Controller;
use lardos_core::{
    lifecycle::Mode,
    protocol::{Operation, Request, VERSION},
    wire, BootstrapStatus,
};
use std::{env, process::ExitCode};

fn main() -> ExitCode {
    let options: Vec<_> = env::args_os().skip(1).collect();
    if options
        .first()
        .is_some_and(|arg| arg == "--demo-development-loop")
    {
        if options.len() != 1 {
            return unsupported();
        }
        return match lardos_controller::development_loop::run_demo() {
            Ok(lines) => {
                for line in lines {
                    println!("{line}");
                }
                println!("Synthetic only; no repositories or tools were accessed.");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("Synthetic development loop failed: {error:?}");
                ExitCode::FAILURE
            }
        };
    }
    #[cfg(target_os = "linux")]
    if options.first().is_some_and(|arg| arg == "--serve-local-ui") {
        if options.len() != 1 {
            return unsupported();
        }
        return match lardos_controller::local_ui::serve() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Graphical prototype failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if options
        .first()
        .is_some_and(|arg| arg == "--list-local-models")
    {
        return if options.len() == 1 {
            list_local_models()
        } else {
            unsupported()
        };
    }
    if options.first().is_some_and(|arg| arg == "--local-model") {
        return if options.len() == 3 {
            match (options[1].to_str(), options[2].to_str()) {
                (Some(name), Some(digest)) => run_local_model(name, digest),
                _ => unsupported(),
            }
        } else {
            unsupported()
        };
    }
    let mut args = env::args_os().skip(1);
    match (args.next(), args.next()) {
        (None, None) => print_status(),
        (Some(arg), None) if arg == "--status" => print_status(),
        #[cfg(target_os = "linux")]
        (Some(arg), Some(root)) if arg == "--probe-storage-root" && args.next().is_none() => {
            probe_storage_root(std::path::Path::new(&root))
        }
        #[cfg(target_os = "linux")]
        (Some(arg), None) if arg == "--serve-private-status" => serve_private_status(None),
        #[cfg(target_os = "linux")]
        (Some(arg), Some(root))
            if arg == "--serve-private-status-root" && args.next().is_none() =>
        {
            serve_private_status(Some(std::path::Path::new(&root)))
        }
        #[cfg(target_os = "linux")]
        (Some(arg), None) if arg == "--probe-private-status" => probe_private_status(),
        #[cfg(target_os = "linux")]
        (Some(arg), None) if arg == "--probe-process-resources" => probe_process_resources(),
        #[cfg(target_os = "linux")]
        (Some(arg), None) if arg == "--probe-cgroup-limits" => probe_cgroup_limits(),
        (Some(arg), None) if arg == "--version" => {
            println!("lardos-controller {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        (Some(arg), None) if arg == "--help" || arg == "-h" => {
            println!("Usage: lardos-controller [--status | --version | --help]");
            println!(
                "Development bootstrap only; autonomous workload execution is not implemented."
            );
            #[cfg(target_os = "linux")]
            println!("--serve-local-ui opens a loopback graphical prototype (URL printed).");
            println!("--list-local-models lists installed local GGUF candidates.");
            println!(
                "--local-model NAME SHA256 reads one prompt from stdin for manual text inference."
            );
            #[cfg(target_os = "linux")]
            println!(
                "Experimental --serve-private-status requires separate inherited Unix sockets for status and bootstrap."
            );
            #[cfg(target_os = "linux")]
            println!("--serve-private-status-root ABSOLUTE_DIRECTORY adds read-only persisted status to an authenticated session.");
            #[cfg(target_os = "linux")]
            println!("Run --probe-private-status for a read-only subprocess communication check.");
            #[cfg(target_os = "linux")]
            println!("Run --probe-storage-root ABSOLUTE_DIRECTORY to observe its Linux mount and available space.");
            #[cfg(target_os = "linux")]
            println!("Run --probe-process-resources for read-only CPU and memory observations.");
            #[cfg(target_os = "linux")]
            println!("Run --probe-cgroup-limits to observe the current Linux cgroup ceilings.");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("Unsupported arguments. No operation performed. See --help.");
            ExitCode::from(2)
        }
    }
}

fn unsupported() -> ExitCode {
    eprintln!("Unsupported arguments. No operation performed. See --help.");
    ExitCode::from(2)
}

fn list_local_models() -> ExitCode {
    match lardos_controller::local_model::list() {
        Ok(models) => {
            if models.is_empty() {
                println!("No installed local GGUF models found on the local Ollama server.");
            }
            for model in models {
                println!("{} {}", model.name, model.digest);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Local model listing failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_local_model(name: &str, digest: &str) -> ExitCode {
    use lardos_controller::local_model::{generate, LocalModel, MAX_PROMPT};
    use std::io::{self, BufRead, IsTerminal, Read};
    if io::stdin().is_terminal() {
        eprintln!("Enter one prompt, then press Enter.");
    }
    let mut bytes = Vec::new();
    if let Err(error) = io::stdin()
        .lock()
        .take((MAX_PROMPT + 1) as u64)
        .read_until(b'\n', &mut bytes)
    {
        eprintln!("Could not read prompt: {error}");
        return ExitCode::FAILURE;
    }
    if bytes.len() > MAX_PROMPT {
        eprintln!("Prompt exceeds the input limit.");
        return ExitCode::FAILURE;
    }
    let prompt = match String::from_utf8(bytes) {
        Ok(prompt) => prompt,
        Err(_) => {
            eprintln!("Prompt must be UTF-8.");
            return ExitCode::FAILURE;
        }
    };
    let selected = LocalModel {
        name: name.to_owned(),
        digest: digest.to_ascii_lowercase(),
    };
    match generate(&selected, prompt.trim_end()) {
        Ok(response) => {
            println!("{response}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Local inference blocked: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(target_os = "linux")]
fn probe_storage_root(root: &std::path::Path) -> ExitCode {
    match storage_probe::open_verified(root).and_then(|root| root.observe_capacity()) {
        Ok(capacity) => {
            let reserve = lardos_core::platform::STORAGE_RESERVE_BYTES;
            println!(
                "storage_probe=ok filesystem=ext4 mount=writable identity=stable available_bytes={} reserve_bytes={} reserve_satisfied={} execution=disabled",
                capacity.available_bytes,
                reserve,
                capacity.available_bytes >= reserve
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Storage root probe blocked ({error:?}).");
            ExitCode::FAILURE
        }
    }
}

#[cfg(target_os = "linux")]
fn probe_process_resources() -> ExitCode {
    match lardos_controller::resource_probe::observe_self() {
        Ok(sample) => {
            println!(
                "resource_probe=ok user_cpu_ticks={} system_cpu_ticks={} resident_bytes={} threads={} enforcement=unverified execution=disabled",
                sample.user_cpu_ticks, sample.system_cpu_ticks, sample.resident_bytes, sample.threads
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Process resource probe blocked ({:?}).", error.kind());
            ExitCode::FAILURE
        }
    }
}

#[cfg(target_os = "linux")]
fn probe_cgroup_limits() -> ExitCode {
    use lardos_controller::cgroup_probe::{self, Ceiling};

    fn display(limit: Ceiling) -> String {
        match limit {
            Ceiling::Unlimited => String::from("max"),
            Ceiling::Finite(value) => value.to_string(),
        }
    }

    match cgroup_probe::observe_self() {
        Ok(observation) => {
            let limits = observation.limits;
            let usage = observation.usage;
            println!(
                "cgroup_probe=ok cpu_quota_us={} cpu_period_us={} memory_max_bytes={} tasks_max={} populated={} cpu_usage_us={} memory_current_bytes={} tasks_current={} ownership=unverified enforcement=unverified execution=disabled",
                display(limits.cpu_quota_us),
                limits.cpu_period_us,
                display(limits.memory_bytes),
                display(limits.tasks),
                limits.populated,
                usage.cpu_usage_us,
                usage.memory_current_bytes,
                usage.tasks_current
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Cgroup limit probe blocked ({:?}).", error.kind());
            ExitCode::FAILURE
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
/// accepts arbitrary operations. The optional root is selected by the launcher.
/// Stdin carries status and stdout supplies the launch token.
#[cfg(target_os = "linux")]
fn serve_private_status(root: Option<&std::path::Path>) -> ExitCode {
    use lardos_controller::private_channel::{
        serve_private_status_session, serve_private_status_session_with_root,
    };
    use std::{io, os::fd::AsFd};

    let result = (|| {
        let status = io::stdin().as_fd().try_clone_to_owned()?;
        let bootstrap = io::stdout().as_fd().try_clone_to_owned()?;
        match root {
            Some(root) => serve_private_status_session_with_root(status, bootstrap, root),
            None => serve_private_status_session(status, bootstrap),
        }
    })();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Private status session closed: {error:?}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(target_os = "linux")]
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
