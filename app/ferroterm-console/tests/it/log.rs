// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The console's log names the route's template and never the path, the
//! query or an id in either, whatever the answer and whatever the filter.

use std::io;
use std::sync::{Arc, Mutex, PoisonError};

use ferrohealth_telemetry::telemetry::{Console as Terminal, Service, Telemetry};
use laravel::config::logging::Logging;
use tracing_subscriber::layer::SubscriberExt as _;
use wiremock::MockServer;

use crate::concepts::server_section;
use crate::provider::{console, get, send};

/// The id every request names, invented.
const NAMED: &str = "Qz7-named-in-the-path";

/// What the log wrote.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl Lines {
    fn text(&self) -> String {
        let written = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&written).into_owned()
    }
}

impl io::Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The log at `level` in `format`, written to the lines it returns, for as
/// long as the guard lives.
fn log(format: &str, level: &str) -> (Lines, tracing::subscriber::DefaultGuard) {
    let logging: Logging = laravel::Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("LOG_FORMAT", format), ("LOG_LEVEL", level)])
        .create()
        .config()
        .logging
        .clone();
    let section = app::log::section(&logging).expect("the level is a filter");
    let lines = Lines::default();
    let written = lines.clone();
    let layers = Telemetry::new(&section, Service::new("console", "0.0.0"))
        .expect("the log builds")
        .layers(&section, &Terminal::new(false, None), move || {
            written.clone()
        })
        .expect("the layers build");
    let subscriber = tracing_subscriber::registry().with(layers.layers);
    (lines, tracing::subscriber::set_default(subscriber))
}

#[tokio::test]
async fn no_line_names_a_path_a_query_or_an_id_in_either() {
    let refusing = MockServer::start().await;
    let released = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port");
    for format in ["json", "text"] {
        for server in [
            server_section(&refusing),
            format!("[ferroterm.server]\nurl = \"http://{released}/\"\n"),
        ] {
            let state = console(None, &server).await;
            let (lines, _logging) = log(format, "trace");
            for uri in [
                format!("/code-system?system=https%3A%2F%2Fexample.org%2F{NAMED}"),
                format!("/concepts?q={NAMED}&system=https%3A%2F%2Fexample.org%2F{NAMED}"),
                format!("/history/resource?id={NAMED}"),
                format!("/audit/event?id={NAMED}"),
                format!("/nowhere/{NAMED}?q={NAMED}"),
            ] {
                send(&state, get(&uri, &[])).await;
            }
            let text = lines.text();
            assert!(!text.contains("Qz7"), "{format}: {text}");
            for route in [
                "/code-system",
                "/concepts",
                "/history/resource",
                "/{fallback}",
            ] {
                assert!(text.contains(route), "{format}: {route}: {text}");
            }
            assert!(text.contains("request_id"), "{format}: {text}");
        }
    }
}

#[test]
fn the_level_is_the_operators_and_the_frameworks_request_line_stays_off() {
    let (lines, _logging) = log("json", "laravel::request=trace,app=warn");
    tracing::error!(target: "laravel::request", "Qz7line");
    tracing::info!(target: "app::quiet", "Qz7quiet");
    tracing::warn!(target: "app::heard", "Qz7heard");
    let text = lines.text();
    assert!(
        !text.contains("Qz7line") && !text.contains("Qz7quiet"),
        "{text}"
    );
    assert!(text.contains("Qz7heard"), "{text}");
}
