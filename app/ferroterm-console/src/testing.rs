// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The console's application under test: the same configuration as
//! [`crate::app::configure`], with the console's own session in memory, an
//! AES-256-GCM key generated for the test process and no SSR.
//!
//! A test builds its [`ConsoleState`] first, since the relying party reads
//! the provider's metadata, then `configure(state).create()`.

use std::sync::LazyLock;

use laravel::crypt::{Cipher, Encrypter};
use laravel::foundation::ApplicationBuilder;

use crate::state::ConsoleState;

/// The key of every application this test process creates, generated when
/// the process first needs it, so a cookie one application set reads in the
/// next one a test creates over the same state.
static KEY: LazyLock<String> = LazyLock::new(|| Encrypter::generate_key(Cipher::Aes256Gcm));

/// The application over `state`, for a test.
pub fn configure(state: ConsoleState) -> ApplicationBuilder {
    crate::app::configure(state)
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "false"),
            ("APP_URL", "https://console.example.org"),
            ("INERTIA_SSR", "false"),
            ("OTEL_SDK_DISABLED", "true"),
            ("SESSION_DRIVER", "memory"),
        ])
        .with_config(|config, _| {
            config.app.key = Some(KEY.clone());
        })
}
