// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The releases and sync runs pages, from the sync service's release
//! listing and run records.
//!
//! A code system is named by the title the server publishes for it, else by
//! its canonical, so no system is a special case. No specification governs
//! these pages: our own design.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::fhir::error::FhirError;
use crate::fhir::sync::record::{
    BuildProgress, FileRead, ImportLane, ImportReport, Releases, RunOutcome, RunRecord, RunSummary,
    ServedRelease, Step, Trigger, When,
};
use crate::view::Failure;
use crate::view::concept::SystemChoice;
use crate::view::listing::Ask;

/// The name the server publishes for `system`, when it publishes one.
fn named(system: &str, choices: &[SystemChoice]) -> Option<String> {
    choices
        .iter()
        .find(|choice| choice.url == system && choice.name != system)
        .map(|choice| choice.name.clone())
}

/// Where a release stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ReleaseState {
    /// It waits in staging for an activation.
    Staged,
    /// The server reads it.
    Served,
}

/// One release the releases list shows.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReleaseRow {
    /// What tells the row from the others.
    pub(crate) key: String,
    /// The directory a served release sits in, which names it.
    pub(crate) name: Option<String>,
    /// The code system it is counted under, or the canonical of a staged
    /// item.
    pub(crate) system: String,
    /// That code system's published name.
    pub(crate) system_name: Option<String>,
    /// Its version identifier.
    pub(crate) version: Option<String>,
    /// The release date the build recorded.
    pub(crate) released: Option<String>,
    /// How many bytes a served release holds.
    pub(crate) bytes: Option<u64>,
    /// Where it stands.
    pub(crate) state: ReleaseState,
    /// Where a staged item came from: a source's name, or `import`.
    pub(crate) source: Option<String>,
}

impl ReleaseRow {
    /// Every staged item, then every served release, as the listing orders
    /// them.
    pub(crate) fn rows(releases: &Releases, choices: &[SystemChoice]) -> Vec<Self> {
        let staged = releases.staged.iter().map(|waiting| Self {
            key: format!("staged {} {}", waiting.canonical, waiting.version),
            name: None,
            system: waiting.canonical.clone(),
            system_name: named(&waiting.canonical, choices),
            version: Some(waiting.version.clone()),
            released: None,
            bytes: None,
            state: ReleaseState::Staged,
            source: Some(waiting.source.clone()),
        });
        let served = releases.served.iter().map(|served| Self {
            key: format!("served {}", served.name),
            name: Some(served.name.clone()),
            system: served.system.clone(),
            system_name: named(&served.system, choices),
            version: served.version.clone(),
            released: served.release_date.clone(),
            bytes: Some(served.bytes),
            state: ReleaseState::Served,
            source: None,
        });
        staged.chain(served).collect()
    }

    /// Whether the row answers the search `ask` and is in one of `states`,
    /// any state when none is picked.
    pub(crate) fn kept(&self, ask: &Ask, states: &[ReleaseState]) -> bool {
        (states.is_empty() || states.contains(&self.state))
            && ask.matches(&[
                self.system.as_str(),
                self.system_name.as_deref().unwrap_or_default(),
                self.version.as_deref().unwrap_or_default(),
                self.name.as_deref().unwrap_or_default(),
            ])
    }

    /// How two rows order on the column `column`, when it sorts.
    pub(crate) fn order(column: &str, left: &Self, right: &Self) -> Option<Ordering> {
        match column {
            "system" => Some(
                left.system_name
                    .as_deref()
                    .unwrap_or(&left.system)
                    .cmp(right.system_name.as_deref().unwrap_or(&right.system)),
            ),
            "released" => Some(left.released.cmp(&right.released)),
            "bytes" => Some(left.bytes.cmp(&right.bytes)),
            "state" => Some(left.state.cmp(&right.state)),
            _other => None,
        }
    }
}

/// Where one step of an import stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum StepState {
    /// It is done.
    Done,
    /// It is running.
    Now,
    /// It is still to come.
    Todo,
    /// It failed.
    Failed,
    /// It was cancelled.
    Cancelled,
}

/// One step of an import, as a page draws it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StepView {
    /// The step.
    pub(crate) step: Step,
    /// Where it stands.
    pub(crate) state: StepState,
}

/// The steps of `import`, of a run that ended with `outcome`, each with
/// where it stands.
fn steps(import: &ImportReport, outcome: RunOutcome) -> Vec<StepView> {
    let reached = import
        .steps
        .iter()
        .position(|step| *step == import.step)
        .unwrap_or_default();
    import
        .steps
        .iter()
        .enumerate()
        .map(|(index, step)| StepView {
            step: *step,
            state: match index.cmp(&reached) {
                Ordering::Less => StepState::Done,
                Ordering::Greater => StepState::Todo,
                Ordering::Equal => match outcome {
                    RunOutcome::Ok => StepState::Done,
                    RunOutcome::Failed => StepState::Failed,
                    RunOutcome::Cancelled => StepState::Cancelled,
                    RunOutcome::Running | RunOutcome::Other => StepState::Now,
                },
            },
        })
        .collect()
}

/// An import, as a page draws it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportView {
    /// The file's own name.
    pub(crate) file: String,
    /// The lane it goes through.
    pub(crate) lane: ImportLane,
    /// What happens once it is built.
    pub(crate) when: When,
    /// The SHA-256 the publisher gave.
    pub(crate) sha256: String,
    /// How many bytes arrived.
    pub(crate) bytes: u64,
    /// Its steps, each with where it stands.
    pub(crate) steps: Vec<StepView>,
    /// The release or resource file it is served under, once known.
    pub(crate) release: Option<String>,
    /// The canonical of what it imported, once known.
    pub(crate) canonical: Option<String>,
    /// Its version, once known.
    pub(crate) version: Option<String>,
    /// The release files the build read, sorted by path.
    pub(crate) files: Vec<FileRead>,
    /// How far the build is, once it has said.
    pub(crate) build: Option<BuildProgress>,
}

impl ImportView {
    /// The view of `import`, of a run that ended with `outcome`.
    pub(crate) fn of(import: &ImportReport, outcome: RunOutcome) -> Self {
        Self {
            file: import.file.clone(),
            lane: import.lane,
            when: import.when,
            sha256: import.sha256.clone(),
            bytes: import.bytes,
            steps: steps(import, outcome),
            release: import.release.clone(),
            canonical: import.canonical.clone(),
            version: import.version.clone(),
            files: import.files.clone(),
            build: import.build,
        }
    }
}

/// The import the service is building, as the releases list leads with it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Building {
    /// The run that builds it.
    pub(crate) id: String,
    /// When it started.
    pub(crate) started: String,
    /// The import.
    pub(crate) import: ImportView,
}

impl Building {
    /// The running import among `runs`, when one is running.
    pub(crate) fn of(runs: &[RunSummary]) -> Option<Self> {
        runs.iter()
            .filter(|run| run.outcome == RunOutcome::Running)
            .find_map(|run| {
                run.import.as_ref().map(|import| Self {
                    id: run.id.clone(),
                    started: run.started.clone(),
                    import: ImportView::of(import, run.outcome),
                })
            })
    }
}

/// The run that imported a release.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportedBy {
    /// The run's identifier.
    pub(crate) run: String,
    /// When it started.
    pub(crate) started: String,
    /// The import.
    pub(crate) import: ImportView,
}

/// A served release's page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReleasePage {
    /// The directory it sits in, which names it.
    pub(crate) name: String,
    /// The code system it is counted under.
    pub(crate) system: String,
    /// That code system's published name.
    pub(crate) system_name: Option<String>,
    /// Its version identifier.
    pub(crate) version: Option<String>,
    /// The release date the build recorded.
    pub(crate) released: Option<String>,
    /// How many bytes it holds.
    pub(crate) bytes: u64,
    /// How many other releases of its code system the server reads.
    pub(crate) others: usize,
    /// The run that imported it through the console, when one did.
    pub(crate) imported: Option<ImportedBy>,
    /// Why the runs could not be read, so whether one imported it is not
    /// known.
    pub(crate) runs_failure: Option<Failure>,
}

impl ReleasePage {
    /// The page of the served release `name`, with the import among `runs`
    /// that built it; `None` when the server reads no release of that name.
    pub(crate) fn of(
        name: &str,
        releases: &Releases,
        runs: Result<&[RunSummary], &FhirError>,
        choices: &[SystemChoice],
    ) -> Option<Self> {
        let served: &ServedRelease = releases.served.iter().find(|served| served.name == name)?;
        let others = releases
            .served
            .iter()
            .filter(|other| other.system == served.system && other.name != served.name)
            .count();
        let imported = runs.unwrap_or_default().iter().find_map(|run| {
            run.import
                .as_ref()
                .filter(|import| import.release.as_deref() == Some(name))
                .map(|import| ImportedBy {
                    run: run.id.clone(),
                    started: run.started.clone(),
                    import: ImportView::of(import, run.outcome),
                })
        });
        Some(Self {
            name: served.name.clone(),
            system: served.system.clone(),
            system_name: named(&served.system, choices),
            version: served.version.clone(),
            released: served.release_date.clone(),
            bytes: served.bytes,
            others,
            imported,
            runs_failure: runs.err().map(Failure::of),
        })
    }
}

/// One run, as the runs list shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RunRow {
    /// The run's identifier.
    pub(crate) id: String,
    /// When it started.
    pub(crate) started: String,
    /// What started it.
    pub(crate) trigger: Trigger,
    /// How it ended.
    pub(crate) outcome: RunOutcome,
    /// How long it took.
    pub(crate) duration_ms: u64,
    /// How many entries it took.
    pub(crate) taken: u64,
    /// How many it left behind, the subscription's included.
    pub(crate) skipped: u64,
    /// How many local codes the release it activated changed.
    pub(crate) findings: u64,
    /// The file an import read.
    pub(crate) file: Option<String>,
}

impl RunRow {
    /// The row of `run`.
    pub(crate) fn of(run: &RunSummary) -> Self {
        Self {
            id: run.id.clone(),
            started: run.started.clone(),
            trigger: run.trigger,
            outcome: run.outcome,
            duration_ms: run.duration_ms,
            taken: run.entries_taken,
            skipped: run
                .entries_skipped
                .saturating_add(run.entries_not_subscribed),
            findings: run.revalidation_findings,
            file: run.import.as_ref().map(|import| import.file.clone()),
        }
    }

    /// Whether the row answers the search `ask`, ends in one of `outcomes`
    /// and was started by one of `triggers`, any when none is picked.
    pub(crate) fn kept(&self, ask: &Ask, outcomes: &[RunOutcome], triggers: &[Trigger]) -> bool {
        (outcomes.is_empty() || outcomes.contains(&self.outcome))
            && (triggers.is_empty() || triggers.contains(&self.trigger))
            && ask.matches(&[
                self.id.as_str(),
                self.started.as_str(),
                self.file.as_deref().unwrap_or_default(),
            ])
    }

    /// How two rows order on the column `column`, when it sorts.
    pub(crate) fn order(column: &str, left: &Self, right: &Self) -> Option<Ordering> {
        match column {
            "started" => Some(left.started.cmp(&right.started)),
            "duration" => Some(left.duration_ms.cmp(&right.duration_ms)),
            "taken" => Some(left.taken.cmp(&right.taken)),
            "skipped" => Some(left.skipped.cmp(&right.skipped)),
            "findings" => Some(left.findings.cmp(&right.findings)),
            _other => None,
        }
    }
}

/// Where an entry a run took stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TakenState {
    /// The server reads it.
    Served,
    /// It waits in staging for an activation.
    Staged,
    /// Taking it failed.
    Failed,
    /// It was built, and the activation did not put it in front of the
    /// server.
    NotServed,
}

/// One entry a run took.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TakenRow {
    /// The source and the place in its list, which tell the row apart.
    pub(crate) key: String,
    /// Its title in the feed.
    pub(crate) title: String,
    /// Its version.
    pub(crate) version: String,
    /// Where the run saw it: `feed` or `fhir-api`.
    pub(crate) origin: String,
    /// How many bytes it downloaded.
    pub(crate) bytes: u64,
    /// Where it stands.
    pub(crate) state: TakenState,
    /// Why taking it failed.
    pub(crate) error: Option<String>,
}

/// One local code a release changed.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FindingRow {
    /// Its place in the record.
    pub(crate) key: usize,
    /// The resource that names the code, as the record names it.
    pub(crate) resource: String,
    /// The code system.
    pub(crate) system: String,
    /// That code system's published name.
    pub(crate) system_name: Option<String>,
    /// The code.
    pub(crate) code: String,
    /// What the release did to it: `inactive`, `absent` or
    /// `outside-value-set`.
    pub(crate) kind: String,
}

/// How the activation of a run ended.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ActivationView {
    /// `auto` or `manual`.
    pub(crate) mode: String,
    /// How many items reached the server.
    pub(crate) activated: usize,
    /// How many stay staged.
    pub(crate) staged: u64,
    /// Whether it was rolled back.
    pub(crate) rolled_back: bool,
    /// Why it failed, when it did.
    pub(crate) error: Option<String>,
}

/// A run's page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RunPage {
    /// The run's identifier.
    pub(crate) id: String,
    /// What started it.
    pub(crate) trigger: Trigger,
    /// How it ended.
    pub(crate) outcome: RunOutcome,
    /// When it started.
    pub(crate) started: String,
    /// When it ended.
    pub(crate) finished: String,
    /// How long it took.
    pub(crate) duration_ms: u64,
    /// What it took.
    pub(crate) taken: Vec<TakenRow>,
    /// How many entries the sources offered.
    pub(crate) seen: u64,
    /// How many it left behind for a reason other than the subscription.
    pub(crate) skipped: usize,
    /// How many it left behind because the subscription does not name them.
    pub(crate) not_subscribed: u64,
    /// How many release directories retention removed.
    pub(crate) removed: usize,
    /// The import it performs, when it is one.
    pub(crate) import: Option<ImportView>,
    /// The release it took out of the served set, when it stopped one.
    pub(crate) stopped: Option<String>,
    /// How its activation ended.
    pub(crate) activation: ActivationView,
    /// The local codes the release it activated changed.
    pub(crate) findings: Vec<FindingRow>,
    /// Everything that went wrong, the sources' included.
    pub(crate) errors: Vec<String>,
    /// The record as the service sent it.
    pub(crate) json: String,
}

impl RunPage {
    /// The page of `record`.
    pub(crate) fn of(record: &RunRecord, choices: &[SystemChoice]) -> Self {
        let activation = &record.activation;
        let unserved = activation.rolled_back || activation.error.is_some();
        let taken = record
            .sources
            .iter()
            .flat_map(|source| {
                source
                    .taken
                    .iter()
                    .enumerate()
                    .map(move |(index, taken)| (source, index, taken))
            })
            .map(|(source, index, taken)| TakenRow {
                key: format!("{} {index}", source.source),
                title: taken.title.clone(),
                version: taken.version.clone(),
                origin: taken.origin.clone(),
                bytes: taken.bytes,
                state: if taken.outcome == RunOutcome::Failed {
                    TakenState::Failed
                } else if unserved {
                    TakenState::NotServed
                } else if activation.mode == "manual" && taken.staged.is_some() {
                    TakenState::Staged
                } else {
                    TakenState::Served
                },
                error: taken.error.clone(),
            })
            .collect();
        let errors = record
            .errors
            .iter()
            .chain(record.sources.iter().flat_map(|source| &source.errors))
            .cloned()
            .collect();
        Self {
            id: record.id.clone(),
            trigger: record.trigger,
            outcome: record.outcome,
            started: record.started.clone(),
            finished: record.finished.clone(),
            duration_ms: record.duration_ms,
            taken,
            seen: record
                .sources
                .iter()
                .map(|source| source.entries_seen.saturating_add(source.api_entries_seen))
                .sum(),
            skipped: record
                .sources
                .iter()
                .map(|source| source.skipped.len())
                .sum(),
            not_subscribed: record
                .sources
                .iter()
                .flat_map(|source| &source.not_subscribed)
                .map(|origin| origin.entries)
                .sum(),
            removed: record.retention.len(),
            import: record
                .import
                .as_ref()
                .map(|import| ImportView::of(import, record.outcome)),
            stopped: record.stopped.as_ref().map(|stopped| stopped.name.clone()),
            activation: ActivationView {
                mode: activation.mode.clone(),
                activated: activation.activated.len(),
                staged: activation.staged,
                rolled_back: activation.rolled_back,
                error: activation.error.clone(),
            },
            findings: record
                .revalidation
                .findings
                .iter()
                .enumerate()
                .map(|(key, finding)| FindingRow {
                    key,
                    resource: finding.resource.clone(),
                    system: finding.system.clone(),
                    system_name: named(&finding.system, choices),
                    code: finding.code.clone(),
                    kind: finding.kind.clone(),
                })
                .collect(),
            errors,
            json: record.text.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fhir::sync::record::{ImportReport, RunSummary};

    fn import(step: Step) -> ImportReport {
        ImportReport {
            file: String::from("findings.zip"),
            steps: vec![Step::Upload, Step::Verify, Step::Build, Step::Stage],
            step,
            ..ImportReport::default()
        }
    }

    fn states(import: &ImportReport, outcome: RunOutcome) -> Vec<StepState> {
        steps(import, outcome)
            .into_iter()
            .map(|step| step.state)
            .collect()
    }

    #[test]
    fn a_running_import_is_done_up_to_its_step_and_running_at_it() {
        assert_eq!(
            states(&import(Step::Build), RunOutcome::Running),
            [
                StepState::Done,
                StepState::Done,
                StepState::Now,
                StepState::Todo
            ]
        );
    }

    #[test]
    fn an_ended_import_marks_its_step_by_how_it_ended() {
        assert_eq!(
            states(&import(Step::Stage), RunOutcome::Ok),
            [StepState::Done; 4]
        );
        assert_eq!(
            states(&import(Step::Verify), RunOutcome::Failed),
            [
                StepState::Done,
                StepState::Failed,
                StepState::Todo,
                StepState::Todo
            ]
        );
        assert_eq!(
            states(&import(Step::Build), RunOutcome::Cancelled).get(2),
            Some(&StepState::Cancelled)
        );
    }

    #[test]
    fn the_releases_list_leads_with_the_running_import() {
        let runs = [
            RunSummary {
                id: String::from("done"),
                outcome: RunOutcome::Ok,
                import: Some(import(Step::Stage)),
                ..RunSummary::default()
            },
            RunSummary {
                id: String::from("now"),
                outcome: RunOutcome::Running,
                import: Some(import(Step::Build)),
                ..RunSummary::default()
            },
        ];
        assert_eq!(
            Building::of(&runs).map(|building| building.id),
            Some(String::from("now"))
        );
        assert!(Building::of(&runs[..1]).is_none(), "no import is running");
    }

    #[test]
    fn a_release_page_counts_the_other_releases_of_its_system() {
        let served = |name: &str, system: &str| ServedRelease {
            name: name.to_owned(),
            system: system.to_owned(),
            ..ServedRelease::default()
        };
        let releases = Releases {
            served: vec![
                served("a-2", "https://x.example/a"),
                served("a-1", "https://x.example/a"),
                served("b-1", "https://x.example/b"),
            ],
            staged: Vec::new(),
        };
        let page = ReleasePage::of("a-1", &releases, Ok(&[]), &[]).expect("a-1 is served");
        assert_eq!(page.others, 1);
        assert_eq!(
            ReleasePage::of("b-1", &releases, Ok(&[]), &[]).map(|page| page.others),
            Some(0)
        );
        assert!(ReleasePage::of("c-1", &releases, Ok(&[]), &[]).is_none());
    }
}
