use neuro_gateway::config::{Config, GatewayRuntimeRole};
mod cli_reconcile;
mod local_installation;

#[cfg(any(windows, target_os = "linux"))]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

const DEFAULT_TOKIO_WORKER_STACK_BYTES: usize = 4 * 1024 * 1024;
const DESKTOP_MANAGED_TOKIO_WORKER_STACK_BYTES: usize = 3 * 1024 * 1024;
const MIN_TOKIO_WORKER_STACK_BYTES: usize = 2 * 1024 * 1024;
const DEFAULT_TOKIO_MAX_BLOCKING_THREADS: usize = 64;
const DESKTOP_MANAGED_TOKIO_MAX_BLOCKING_THREADS: usize = 16;

fn maybe_handle_meta_cli() -> bool {
    let mut args = std::env::args();
    let _program = args.next();
    let first = match args.next() {
        Some(value) => value,
        None => return false,
    };

    if args.next().is_some() {
        return false;
    }

    match first.as_str() {
        "-h" | "--help" => {
            println!(
                "\
Usage: gateway [OPTIONS]

Environment-driven runtime:
  GATEWAY_RUNTIME_ROLE   splitter | worker | standalone
  GATEWAY_REDIS_URL      Redis connection string for server deployments
  GATEWAY_DATA_DIR       explicit local data root (default: exe/.ng if present, else ~/.ng)
  PORT                   bind port for worker / standalone runtime

Common validation entrypoints:
  powershell -File tools/verify-gateway-release-candidate.ps1
  powershell -File tools/verify-gateway-line.ps1 -All

Meta options:
  -h, --help             Print this help
  -V, --version          Print version"
            );
            true
        }
        "-V" | "--version" => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            true
        }
        _ => false,
    }
}

#[cfg(test)]
fn parse_tokio_worker_stack_bytes(raw: Option<&str>) -> Result<usize, String> {
    parse_tokio_worker_stack_bytes_for_mode(raw, false)
}

fn parse_tokio_worker_stack_bytes_for_mode(
    raw: Option<&str>,
    desktop_managed: bool,
) -> Result<usize, String> {
    let default_bytes = if desktop_managed {
        DESKTOP_MANAGED_TOKIO_WORKER_STACK_BYTES
    } else {
        DEFAULT_TOKIO_WORKER_STACK_BYTES
    };
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(default_bytes);
    };

    let parsed = raw
        .parse::<usize>()
        .map_err(|error| format!("invalid integer '{raw}': {error}"))?;

    if parsed < MIN_TOKIO_WORKER_STACK_BYTES {
        return Err(format!(
            "value {parsed} is below the minimum supported {MIN_TOKIO_WORKER_STACK_BYTES} bytes"
        ));
    }

    Ok(parsed)
}

fn resolve_tokio_worker_threads(
    raw: Option<&str>,
    desktop_managed: bool,
    available_parallelism: usize,
) -> Result<Option<usize>, String> {
    if let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) {
        let parsed = raw
            .parse::<usize>()
            .map_err(|error| format!("invalid integer '{raw}': {error}"))?;
        if parsed == 0 {
            return Err("value 0 must be at least 1".to_string());
        }
        return Ok(Some(parsed));
    }
    if desktop_managed {
        return Ok(Some(available_parallelism.clamp(2, 4)));
    }
    Ok(None)
}

#[cfg(test)]
fn resolve_tokio_max_blocking_threads(raw: Option<&str>) -> Result<usize, String> {
    resolve_tokio_max_blocking_threads_for_mode(raw, false)
}

fn resolve_tokio_max_blocking_threads_for_mode(
    raw: Option<&str>,
    desktop_managed: bool,
) -> Result<usize, String> {
    let default_threads = if desktop_managed {
        DESKTOP_MANAGED_TOKIO_MAX_BLOCKING_THREADS
    } else {
        DEFAULT_TOKIO_MAX_BLOCKING_THREADS
    };
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(default_threads);
    };
    let parsed = raw
        .parse::<usize>()
        .map_err(|error| format!("invalid integer '{raw}': {error}"))?;
    if parsed == 0 {
        return Err("value 0 must be at least 1".to_string());
    }
    Ok(parsed)
}

async fn async_main(worker_stack_bytes: usize) -> anyhow::Result<()> {
    let mut config =
        Config::from_env().map_err(|error| anyhow::anyhow!("Config error: {}", error))?;
    neuro_gateway::http_client::proxy_settings::initialize(&config.console.state_dir)
        .map_err(anyhow::Error::msg)?;
    neuro_gateway::console::diagnostics::logging::initialize(&mut config.console)
        .map_err(anyhow::Error::msg)?;

    tracing::info!(
        worker_stack_bytes,
        "Tokio worker thread stack size configured"
    );

    match config.runtime_role {
        GatewayRuntimeRole::Splitter => {
            neuro_gateway::splitter::SplitterManager::new(config)?
                .run()
                .await
        }
        GatewayRuntimeRole::Worker | GatewayRuntimeRole::Standalone => {
            neuro_gateway::runtime::run_gateway_runtime(config).await
        }
    }
}

fn main() -> anyhow::Result<()> {
    // A one-shot child must never start the server, acquire a data lease or read .env.
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--aistudio-runtime")) {
        #[cfg(feature = "aistudio-waa")]
        {
            let mut args = std::env::args_os().skip(2);
            match args.next() {
                None => neuro_gateway::upstream::aistudio::run_isolated_host(),
                Some(flag)
                    if flag == "--check-linked"
                        && args.next().is_none()
                        && gateway_aistudio_waa::runtime_linked() =>
                {
                    println!("aistudio-waa-linked");
                    return Ok(());
                }
                _ => {}
            }
        }
        std::process::exit(2);
    }
    if let Some(result) = cli_reconcile::maybe_run_reconcile_cli() {
        match result {
            Ok(0) => return Ok(()),
            Ok(code) => std::process::exit(code),
            Err(error) => {
                eprintln!("reconcile-storage failed: {error}");
                std::process::exit(1);
            }
        }
    }
    if maybe_handle_meta_cli() {
        return Ok(());
    }

    let _ = rustls::crypto::ring::default_provider().install_default();
    let local_data_lease = local_installation::configure()?;
    let desktop_managed = std::env::var("GATEWAY_DESKTOP_MANAGED").as_deref() == Ok("1");
    // Desktop-managed instances receive a complete, isolated environment.
    // Do not discover another deployment's .env in the package or its parents.
    if local_data_lease.is_none() && !desktop_managed {
        dotenvy::dotenv().ok();
    }

    let default_stack_bytes = if desktop_managed {
        DESKTOP_MANAGED_TOKIO_WORKER_STACK_BYTES
    } else {
        DEFAULT_TOKIO_WORKER_STACK_BYTES
    };
    let worker_stack_bytes = match parse_tokio_worker_stack_bytes_for_mode(
        std::env::var("GATEWAY_TOKIO_WORKER_STACK_BYTES")
            .ok()
            .as_deref(),
        desktop_managed,
    ) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!(
                "Invalid GATEWAY_TOKIO_WORKER_STACK_BYTES override ({error}); falling back to default {default_stack_bytes} bytes."
            );
            default_stack_bytes
        }
    };
    let available_parallelism = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(4);
    let worker_threads = match resolve_tokio_worker_threads(
        std::env::var("GATEWAY_TOKIO_WORKER_THREADS")
            .ok()
            .as_deref(),
        desktop_managed,
        available_parallelism,
    ) {
        Ok(threads) => threads,
        Err(error) => {
            eprintln!("Invalid GATEWAY_TOKIO_WORKER_THREADS override ({error}); using default.");
            if desktop_managed {
                Some(available_parallelism.clamp(2, 4))
            } else {
                None
            }
        }
    };
    let default_blocking_threads = if desktop_managed {
        DESKTOP_MANAGED_TOKIO_MAX_BLOCKING_THREADS
    } else {
        DEFAULT_TOKIO_MAX_BLOCKING_THREADS
    };
    let max_blocking_threads = match resolve_tokio_max_blocking_threads_for_mode(
        std::env::var("GATEWAY_TOKIO_MAX_BLOCKING_THREADS")
            .ok()
            .as_deref(),
        desktop_managed,
    ) {
        Ok(limit) => limit,
        Err(error) => {
            eprintln!(
                "Invalid GATEWAY_TOKIO_MAX_BLOCKING_THREADS override ({error}); falling back to {default_blocking_threads}."
            );
            default_blocking_threads
        }
    };
    let mut builder = tokio::runtime::Builder::new_multi_thread();
    builder
        .enable_all()
        .thread_stack_size(worker_stack_bytes)
        .max_blocking_threads(max_blocking_threads);
    if let Some(threads) = worker_threads {
        builder.worker_threads(threads);
    }
    let runtime = builder.build()?;
    runtime.block_on(async_main(worker_stack_bytes))
}

#[cfg(test)]
mod tests {
    use super::{
        parse_tokio_worker_stack_bytes, parse_tokio_worker_stack_bytes_for_mode,
        resolve_tokio_max_blocking_threads, resolve_tokio_max_blocking_threads_for_mode,
        resolve_tokio_worker_threads, DEFAULT_TOKIO_MAX_BLOCKING_THREADS,
        DEFAULT_TOKIO_WORKER_STACK_BYTES, DESKTOP_MANAGED_TOKIO_MAX_BLOCKING_THREADS,
        DESKTOP_MANAGED_TOKIO_WORKER_STACK_BYTES, MIN_TOKIO_WORKER_STACK_BYTES,
    };

    #[test]
    fn tokio_worker_stack_bytes_defaults_when_unset() {
        assert_eq!(
            parse_tokio_worker_stack_bytes(None).expect("default stack bytes"),
            DEFAULT_TOKIO_WORKER_STACK_BYTES
        );
        assert_eq!(
            parse_tokio_worker_stack_bytes_for_mode(None, true)
                .expect("desktop-managed stack bytes"),
            DESKTOP_MANAGED_TOKIO_WORKER_STACK_BYTES
        );
    }

    #[test]
    fn tokio_thread_pool_bounds_desktop_sidecar_and_blocking_pool() {
        assert_eq!(
            resolve_tokio_worker_threads(None, true, 16).expect("desktop worker threads"),
            Some(4)
        );
        assert_eq!(
            resolve_tokio_worker_threads(None, false, 16).expect("server worker threads"),
            None
        );
        assert_eq!(
            resolve_tokio_worker_threads(Some("6"), true, 16).expect("explicit worker override"),
            Some(6)
        );
        assert_eq!(
            resolve_tokio_max_blocking_threads(None).expect("default max blocking"),
            DEFAULT_TOKIO_MAX_BLOCKING_THREADS
        );
        assert_eq!(
            resolve_tokio_max_blocking_threads_for_mode(None, true)
                .expect("desktop-managed max blocking"),
            DESKTOP_MANAGED_TOKIO_MAX_BLOCKING_THREADS
        );
    }

    #[test]
    fn tokio_worker_stack_bytes_accepts_valid_override() {
        assert_eq!(
            parse_tokio_worker_stack_bytes(Some("8388608")).expect("valid override"),
            8 * 1024 * 1024
        );
    }

    #[test]
    fn tokio_worker_stack_bytes_rejects_non_numeric_override() {
        let error =
            parse_tokio_worker_stack_bytes(Some("not-a-number")).expect_err("invalid override");
        assert!(error.contains("invalid integer"));
    }

    #[test]
    fn tokio_worker_stack_bytes_rejects_too_small_override() {
        let below_minimum = (MIN_TOKIO_WORKER_STACK_BYTES - 1).to_string();
        let error = parse_tokio_worker_stack_bytes(Some(&below_minimum))
            .expect_err("below-minimum override");
        assert!(error.contains("below the minimum supported"));
    }
}
