// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The `[audit]` table both services read.
//!
//! No specification governs the table: our own design, in the family's shape
//! for an outbound TLS table (`ferrohealth-config`'s `TlsClientSection`).

use std::path::PathBuf;

use ferrohealth_config::tls::TlsClientSection;
use serde::{Deserialize, Serialize};

/// Where the audit trail sends its messages.
///
/// With no `repository` the trail keeps its recent events in memory alone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct AuditSection {
    /// The Audit Record Repository: `tls://host[:port]` (port 6514 when
    /// unset), or `tcp://host:port` for a development repository reached
    /// without encryption.
    pub repository: Option<String>,
    /// The spool directory the messages wait in until the repository takes
    /// them; in memory when unset, so a restart loses the undelivered ones.
    pub spool_dir: Option<PathBuf>,
    /// The `AuditSourceID` and syslog `HOSTNAME` of every message; the
    /// service name when unset.
    pub source_id: Option<String>,
    /// The `AuditEnterpriseSiteID`, when the deployment names one.
    pub enterprise_site: Option<String>,
    /// The client identity and trust roots of a `tls://` repository.
    pub tls: TlsClientSection,
}
