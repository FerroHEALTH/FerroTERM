// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The binary's run path to its exit code: a configuration
//! the console refuses (`EX_CONFIG`, BSD `sysexits.h`), `config check` and
//! `healthcheck`.

use std::error::Error;
use std::fmt;
use std::path::Path;
use std::process::ExitCode;

use app::command::{CONFIG_ENV, Environment, run};
use ferrohealth_server::run::chain;

/// The exit code of a configuration the console refuses.
const EX_CONFIG: u8 = ferrohealth_server::run::EXIT_CONFIG.get();

/// Runs the binary with `args` after its name, reading the configuration
/// file `config` and asking port `port` for its health.
fn exit(args: &[&str], config: Option<&str>, port: Option<u16>) -> ExitCode {
    let args: Vec<String> = std::iter::once("ferroterm-console")
        .chain(args.iter().copied())
        .map(str::to_owned)
        .collect();
    let environment = Environment {
        config: config.map(std::path::PathBuf::from),
        port,
    };
    run(&args, &environment)
}

/// Writes `text` as a configuration file under `dir` and returns its path.
fn config_file(dir: &Path, text: &str) -> String {
    let path = dir.join("console.toml");
    std::fs::write(&path, text).expect("the file is written");
    path.to_string_lossy().into_owned()
}

#[test]
fn config_check_accepts_a_valid_configuration() {
    let dir = tempfile::tempdir().expect("a directory");
    let path = config_file(
        dir.path(),
        "[ferroterm.server]\nurl = \"http://127.0.0.1:8080/\"\n",
    );
    assert_eq!(
        ExitCode::SUCCESS,
        exit(&["config", "check"], Some(&path), None)
    );
}

/// An `[oidc]` issuer and redirection URIs written with a password in their
/// userinfo reach neither stream of `config check` (RFC 3986 §3.2.1: the
/// password is never rendered in clear text).
#[test]
fn config_check_never_renders_an_oidc_password() {
    let dir = tempfile::tempdir().expect("a directory");
    let path = config_file(
        dir.path(),
        "[oidc]\nissuer = \"https://u:SYNTH_ISSUER_PW@idp.example.org/realms/r\"\nclient_id = \"ferroterm-console\"\nredirect_uri = \"https://u:SYNTH_REDIRECT_PW@console.example.org/auth/callback\"\npost_logout_redirect_uri = \"https://u:SYNTH_LOGOUT_PW@console.example.org/\"\n",
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ferroterm-console"))
        .env(CONFIG_ENV, &path)
        .args(["config", "check"])
        .output()
        .expect("the binary runs");
    assert_eq!(
        Some(i32::from(EX_CONFIG)),
        output.status.code(),
        "userinfo is refused"
    );
    for shown in [&output.stdout, &output.stderr] {
        let shown = String::from_utf8_lossy(shown);
        assert!(
            !shown.contains("SYNTH_"),
            "no oidc password reaches config check"
        );
    }
}

#[test]
fn a_configuration_that_does_not_resolve_exits_with_ex_config() {
    let dir = tempfile::tempdir().expect("a directory");
    let path = config_file(
        dir.path(),
        "[ferroterm.server]\nurl = \"http://127.0.0.1:8080/\"\ntimeout = \"0s\"\n",
    );
    assert_eq!(
        ExitCode::from(EX_CONFIG),
        exit(&["config", "check"], Some(&path), None)
    );
    assert_eq!(
        ExitCode::from(EX_CONFIG),
        exit(&[], Some(&path), None),
        "serve refuses it before it binds anything"
    );
}

#[test]
fn a_configuration_file_that_does_not_parse_exits_with_ex_config() {
    let dir = tempfile::tempdir().expect("a directory");
    let path = config_file(dir.path(), "[ferroterm.server]\nunknown_key = 1\n");
    assert_eq!(
        ExitCode::from(EX_CONFIG),
        exit(&["config", "check"], Some(&path), None)
    );
}

#[test]
fn a_configuration_file_that_cannot_be_read_exits_with_ex_config() {
    let dir = tempfile::tempdir().expect("a directory");
    let missing = dir.path().join("absent.toml");
    assert_eq!(
        ExitCode::from(EX_CONFIG),
        exit(&["config", "check"], Some(&missing.to_string_lossy()), None)
    );
}

/// A loopback port nothing listens on.
fn closed_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    let port = listener.local_addr().expect("an address").port();
    drop(listener);
    port
}

#[test]
fn a_healthcheck_reads_no_configuration_and_reports_not_up_rather_than_ex_config() {
    let dir = tempfile::tempdir().expect("a directory");
    let path = config_file(
        dir.path(),
        "[ferroterm.server]\nurl = \"http://127.0.0.1:8080/\"\ntimeout = \"0s\"\n",
    );
    assert_eq!(
        ExitCode::FAILURE,
        exit(&["healthcheck"], Some(&path), Some(closed_port()))
    );
}

#[test]
fn a_healthcheck_with_no_console_listening_fails() {
    assert_eq!(
        ExitCode::FAILURE,
        exit(&["healthcheck"], None, Some(closed_port()))
    );
}

#[test]
fn a_healthcheck_of_a_serving_console_succeeds() {
    let runtime = tokio::runtime::Runtime::new().expect("a runtime");
    let listener = runtime
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .expect("a free port");
    let port = listener.local_addr().expect("an address").port();
    let state = runtime.block_on(crate::provider::console(None, ""));
    let application = app::testing::configure(state).create();
    runtime
        .block_on(application.boot())
        .expect("the application boots");
    runtime.spawn(async move {
        axum::serve(listener, application.into_router())
            .await
            .expect("the console serves");
    });
    // The probe gives up after its own few seconds, so the first request, which waits for
    // the console to be ready however long that takes, is not the probe's.
    runtime
        .block_on(reqwest::get(format!("http://127.0.0.1:{port}/up")))
        .expect("the console answers");
    assert_eq!(ExitCode::SUCCESS, exit(&["healthcheck"], None, Some(port)));
}

/// An error with an optional cause, for the chain.
#[derive(Debug)]
struct Layer {
    text: &'static str,
    source: Option<Box<Layer>>,
}

impl fmt::Display for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.text)
    }
}

impl Error for Layer {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source
            .as_deref()
            .map(|layer| -> &(dyn Error + 'static) { layer })
    }
}

#[test]
fn an_error_renders_with_every_cause_in_its_chain() {
    let error = Layer {
        text: "cannot start",
        source: Some(Box::new(Layer {
            text: "the file cannot be read",
            source: Some(Box::new(Layer {
                text: "permission denied",
                source: None,
            })),
        })),
    };
    assert_eq!(
        "cannot start: the file cannot be read: permission denied",
        chain(&error)
    );
    assert_eq!(
        "alone",
        chain(&Layer {
            text: "alone",
            source: None
        })
    );
}
