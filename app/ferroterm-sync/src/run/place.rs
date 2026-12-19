// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! Putting staged items in front of the server, then revalidating the
//! deployment's own resources and pruning what the new release superseded.
//!
//! No FHIR specification governs this: our own design.

use crate::reason;
use crate::record::{Activated, RunRecord};
use crate::state::{Staged, State};

use super::Service;

impl Service {
    /// Moves what is staged into place, reloads, and prunes what it replaced.
    pub(super) async fn place_pending(&self, state: &mut State, record: &mut RunRecord) {
        let pending = core::mem::take(&mut state.pending);
        self.place(state, pending, record).await;
    }

    /// Moves `pending` into place, reloads, and prunes what it replaced; on a
    /// failure `pending` goes back to wait in staging.
    pub(super) async fn place(
        &self,
        state: &mut State,
        pending: Vec<Staged>,
        record: &mut RunRecord,
    ) {
        let placed = match crate::activate::place(&pending).await {
            Ok(placed) => placed,
            Err(error) => {
                let text = reason(&error);
                record.activation.error = Some(text.clone());
                record.fail(text);
                state.pending.extend(pending);
                return;
            }
        };
        match self.admin.reload().await {
            Ok(reply) => record.activation.reloads.push(reply),
            Err(error) => {
                record.activation.reloads.extend(error.reply());
                crate::activate::undo(&placed).await;
                record.activation.rolled_back = true;
                let text = reason(&error);
                record.activation.error = Some(text.clone());
                record.fail(text);
                state.pending.extend(pending);
                return;
            }
        }
        for one in &placed {
            state.hold(&one.item.canonical, &one.item.version, one.item.date);
            record.activation.activated.push(Activated {
                lane: one.item.lane.as_str().to_owned(),
                target: one.item.target.clone(),
                canonical: one.item.canonical.clone(),
                version: one.item.version.clone(),
            });
        }
        self.revalidate(record).await;
        self.prune(record).await;
    }

    /// Checks the deployment's own value sets and maps against the new set.
    ///
    /// The release is served by the time this runs, so a check that cannot be
    /// performed is reported in the record rather than failing the run: the
    /// finding list is a report for a terminologist, and the service never
    /// edits local content.
    async fn revalidate(&self, record: &mut RunRecord) {
        let Some(client) = self.fhir.as_ref() else {
            record.revalidation.skipped = Some(String::from(
                "no [fhir] url is configured, so local resources were not revalidated",
            ));
            return;
        };
        let checked = crate::revalidate::revalidate(client, &record.activation.activated).await;
        match checked {
            Ok(report) => {
                for finding in &report.findings {
                    tracing::warn!(
                        resource = finding.resource,
                        system = finding.system,
                        code = finding.code,
                        kind = finding.kind.as_str(),
                        "the activated release changed a local code"
                    );
                }
                record.revalidation = report;
            }
            Err(error) => {
                let text = reason(&error);
                tracing::warn!(error = text, "the local resources were not revalidated");
                record.revalidation.skipped = Some(text);
            }
        }
    }

    /// Keeps the configured number of releases and reloads when it removed any.
    async fn prune(&self, record: &mut RunRecord) {
        let root = self.config.index_root.clone();
        let keep = self.config.retention;
        let pruned =
            tokio::task::spawn_blocking(move || crate::retention::prune(&root, keep)).await;
        let report = match pruned {
            Ok(Ok(report)) => report,
            Ok(Err(error)) => {
                let text = reason(&error);
                record.fail(text);
                return;
            }
            Err(error) => {
                record.fail(format!("the retention task did not finish: {error}"));
                return;
            }
        };
        if report.pruned.is_empty() {
            return;
        }
        record.retention = report.pruned;
        match self.admin.reload().await {
            Ok(reply) => record.activation.reloads.push(reply),
            Err(error) => {
                let text = reason(&error);
                tracing::warn!(
                    error = text,
                    "the server was not told that a superseded release is gone"
                );
                record.fail(text);
            }
        }
    }
}
