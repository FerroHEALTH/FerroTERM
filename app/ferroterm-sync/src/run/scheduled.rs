// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! When a run starts by itself: the next due time under the schedule in
//! force, and the loop that waits for it.

use std::sync::Arc;

use super::Service;
use crate::reason;
use crate::record::{RunRecord, Trigger};
use crate::schedule::ScheduleError;

impl Service {
    /// When the next scheduled run is due.
    ///
    /// # Errors
    ///
    /// Returns [`ScheduleError`] when the due time falls outside the range a
    /// timestamp holds.
    pub async fn next_due(&self) -> Result<Option<jiff::Timestamp>, ScheduleError> {
        let last = self.state.lock().await.last_run;
        self.live().plan.next_after(last, self.clock.now())
    }

    /// Waits for the next scheduled run and performs it.
    ///
    /// Answers `None` when no schedule is configured, which is a service that
    /// runs only when it is asked to.
    pub async fn wait_and_run(&self) -> Option<RunRecord> {
        let due = match self.next_due().await {
            Ok(due) => due?,
            Err(error) => {
                tracing::error!(error = reason(&error), "the next run cannot be computed");
                return None;
            }
        };
        tracing::info!(due = %due, "waiting for the next scheduled run");
        self.clock.sleep_until(due).await;
        Some(self.run(Trigger::Schedule).await)
    }

    /// Performs scheduled runs until `shutdown` completes.
    ///
    /// A change to the schedule wakes the wait and computes the next due time
    /// again; with no schedule, the service waits for one.
    pub async fn serve_schedule(self: Arc<Self>, shutdown: impl Future<Output = ()> + Send) {
        let mut shutdown = Box::pin(shutdown);
        loop {
            let changed = self.changed.notified();
            let due = match self.next_due().await {
                Ok(due) => due,
                Err(error) => {
                    tracing::error!(error = reason(&error), "the next run cannot be computed");
                    None
                }
            };
            let wait = async {
                if let Some(due) = due {
                    tracing::info!(due = %due, "waiting for the next scheduled run");
                    self.clock.sleep_until(due).await;
                } else {
                    tracing::info!("no schedule is set; runs start on request only");
                    core::future::pending::<()>().await;
                }
            };
            tokio::select! {
                () = wait => {}
                () = changed => continue,
                () = &mut shutdown => break,
            }
            tokio::select! {
                _ = self.run(Trigger::Schedule) => {}
                () = &mut shutdown => break,
            }
        }
    }
}
