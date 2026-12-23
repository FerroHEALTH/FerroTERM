// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The run path of the binary: the configuration read, the state built,
//! and the application run; or one of the two jobs that need neither.
//!
//! `config check` reads the configuration file and builds every outbound
//! client, without a request to the provider or the server. `healthcheck`
//! asks the console on this host for `/up`, for a container image with no
//! shell. Every other command line goes to Laravel, whose empty command line
//! serves. A configuration the console refuses exits with `EX_CONFIG` (BSD
//! `sysexits.h`), before anything binds.

#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a job's one-line answer goes to standard output, its refusal to standard error"
)]

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use ferrohealth_server::run::{EXIT_CONFIG, chain};

use crate::config::Config;
use crate::config::settings::Settings;
use crate::routes::probe::UP;
use crate::state::{ConsoleState, Upstreams};

/// The environment variable naming the configuration file.
pub const CONFIG_ENV: &str = "FERROTERM_CONSOLE_CONFIG";

/// How long the healthcheck waits for `/up`.
const HEALTHCHECK_TIMEOUT: Duration = Duration::from_secs(3);

/// What the run path reads from the process environment.
#[derive(Debug, Clone, Default)]
pub struct Environment {
    /// The configuration file, from [`CONFIG_ENV`].
    pub config: Option<PathBuf>,
    /// The port Laravel serves on, from `SERVER_PORT`, 8000 when unset.
    pub port: Option<u16>,
}

impl Environment {
    /// The environment of this process.
    #[must_use]
    #[expect(
        clippy::disallowed_methods,
        reason = "the binary reads the variable naming its file and Laravel's port"
    )]
    pub fn of_process() -> Self {
        Self {
            config: std::env::var_os(CONFIG_ENV).map(PathBuf::from),
            port: std::env::var("SERVER_PORT")
                .ok()
                .and_then(|port| port.parse().ok()),
        }
    }
}

/// Why the run path stopped before Laravel ran.
enum Refusal {
    /// The configuration, or what is built from it, was refused.
    Config(String),
    /// Anything else.
    Failed(String),
}

/// Runs the command line `args`, the binary's name first, in `environment`.
pub fn run(args: &[String], environment: &Environment) -> ExitCode {
    let words: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let outcome = match words.as_slice() {
        ["healthcheck"] => healthcheck(environment.port.unwrap_or(8000)),
        ["config", "check"] => settings(environment).and_then(|settings| {
            Upstreams::of(&settings).map_err(|error| Refusal::Config(chain(&error)))?;
            println!("ferroterm-console: the configuration is valid");
            Ok(ExitCode::SUCCESS)
        }),
        _ => serve(environment),
    };
    outcome.unwrap_or_else(|refusal| {
        let (code, reason) = match refusal {
            Refusal::Config(reason) => (ExitCode::from(EXIT_CONFIG.get()), reason),
            Refusal::Failed(reason) => (ExitCode::FAILURE, reason),
        };
        eprintln!("ferroterm-console: {reason}");
        code
    })
}

/// Builds the state and runs Laravel.
fn serve(environment: &Environment) -> Result<ExitCode, Refusal> {
    let settings = settings(environment)?;
    install_tls_provider();
    let runtime = tokio::runtime::Runtime::new().map_err(|error| Refusal::Failed(chain(&error)))?;
    let state = runtime
        .block_on(ConsoleState::new(settings))
        .map_err(|error| Refusal::Config(chain(&error)))?;
    drop(runtime);
    let application = crate::app::configure(state)
        .try_create()
        .map_err(|error| Refusal::Config(chain(&error)))?;
    let _log = crate::log::start(&application.config().logging)
        .map_err(|error| Refusal::Config(chain(&error)))?;
    Ok(application.run())
}

/// Installs the family TLS provider as the rustls process default, unless one
/// is installed already, so every client the console builds offers
/// X25519MLKEM768 first.
fn install_tls_provider() {
    // NOTE: RFC 10024; rustls 0.23.48 orders its default groups P-384 before
    // X25519, and reqwest builds a client over the process default.
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        // An `Err` means another caller installed one first, which serves.
        drop(rustls::crypto::CryptoProvider::install_default(
            std::sync::Arc::unwrap_or_clone(ferrohealth_server::tls::provider()),
        ));
    }
}

/// The resolved configuration of the environment's file.
fn settings(environment: &Environment) -> Result<Settings, Refusal> {
    Config::load(environment.config.as_deref(), &[])
        .and_then(Settings::from_loaded)
        .map_err(|error| Refusal::Config(chain(&error)))
}

/// Asks the console on loopback `port` for `/up`.
fn healthcheck(port: u16) -> Result<ExitCode, Refusal> {
    let url = format!("http://127.0.0.1:{port}{UP}");
    let runtime = tokio::runtime::Runtime::new().map_err(|error| Refusal::Failed(chain(&error)))?;
    let status = runtime
        .block_on(async {
            reqwest::Client::builder()
                .timeout(HEALTHCHECK_TIMEOUT)
                .build()?
                .get(&url)
                .send()
                .await
                .map(|response| response.status())
        })
        .map_err(|error| Refusal::Failed(chain(&error.without_url())))?;
    if status.is_success() {
        println!("ferroterm-console: {url} answered {status}");
        Ok(ExitCode::SUCCESS)
    } else {
        Err(Refusal::Failed(format!("{url} answered {status}")))
    }
}
