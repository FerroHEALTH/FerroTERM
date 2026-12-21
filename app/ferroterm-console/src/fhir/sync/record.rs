// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The sync service's run records and release listing, in the elements a
//! screen draws.
//!
//! Every element is optional here, so a record a newer service writes still
//! draws, and a closed set the service may grow keeps a value this console
//! predates as `Other`. No specification governs these documents: they are
//! FerroTERM's own.

#![expect(
    clippy::disallowed_types,
    reason = "the sync service writes its run records as JSON"
)]

use serde::{Deserialize, Serialize};

/// How one run ended, as the service records it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum RunOutcome {
    /// Everything the run attempted worked.
    Ok,
    /// Something failed; what the server serves is unchanged.
    Failed,
    /// The run is still going: an import builds after its request answered.
    Running,
    /// The run was cancelled before it changed what the server serves.
    Cancelled,
    /// An outcome this console predates.
    #[default]
    #[serde(other)]
    Other,
}

/// What started a run, as the service records it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Trigger {
    /// The schedule.
    Schedule,
    /// A run asked for on the admin listener.
    Manual,
    /// The `run-once` command.
    RunOnce,
    /// An activation of what was staged.
    Activate,
    /// An imported release.
    Import,
    /// A release taken out of the served set.
    StopServing,
    /// A trigger this console predates.
    #[default]
    #[serde(other)]
    Other,
}

/// The lane an imported file goes through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ImportLane {
    /// A release archive, built by the offline build.
    Rf2,
    /// One FHIR `CodeSystem`, `ValueSet` or `ConceptMap` as JSON.
    Fhir,
    /// A lane this console predates.
    #[default]
    #[serde(other)]
    Other,
}

/// What happens to an import once it is built.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum When {
    /// It waits in staging for an activation.
    Stage,
    /// It is put in front of the server at once.
    Serve,
    /// A choice this console predates.
    #[default]
    #[serde(other)]
    Other,
}

/// One step of an import, in the order an import takes them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Step {
    /// The archive arrives.
    Upload,
    /// Its digest is checked against the publisher's.
    Verify,
    /// The offline build turns an archive into a release.
    Build,
    /// A FHIR resource is read for its identity.
    Read,
    /// The result waits in staging.
    Stage,
    /// The result is put in front of the server, which reloads.
    Serve,
    /// A step this console predates.
    #[default]
    #[serde(other)]
    Other,
}

/// A stage of the offline build, as its account names it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum BuildStage {
    /// The release files are taken from the archive.
    Files,
    /// The rows are read and numbered.
    Read,
    /// The index is written.
    Index,
    /// The manifest naming the edition is written.
    Manifest,
    /// The build ended with its artifact written.
    Done,
    /// A stage this console predates.
    #[default]
    #[serde(other)]
    Other,
}

/// How far the offline build of an import is, as its account says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct BuildProgress {
    /// The stage it is in.
    pub(crate) stage: BuildStage,
    /// The share of the build done, in percent: work done, never time.
    pub(crate) percent: u8,
}

/// A release file the offline build read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct FileRead {
    /// Its path in the archive.
    pub(crate) path: String,
    /// Its rows after the header line.
    pub(crate) rows: u64,
    /// The SHA-256 of its bytes, lowercase.
    pub(crate) sha256: String,
}

/// An import, as its run record carries it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct ImportReport {
    /// The file's own name.
    pub(crate) file: String,
    /// The lane it went through.
    pub(crate) lane: ImportLane,
    /// What happens once it is built.
    pub(crate) when: When,
    /// The SHA-256 the publisher gave, lowercase.
    pub(crate) sha256: String,
    /// How many bytes arrived.
    pub(crate) bytes: u64,
    /// The steps this import takes, in order.
    pub(crate) steps: Vec<Step>,
    /// The step it has reached: the one running, the one that failed or was
    /// cancelled, or the last one once it succeeded.
    pub(crate) step: Step,
    /// The name the release or resource file is served under, once known.
    pub(crate) release: Option<String>,
    /// The canonical identifier of what was imported, once known.
    pub(crate) canonical: Option<String>,
    /// Its version identifier, once known.
    pub(crate) version: Option<String>,
    /// The release files the offline build read, sorted by path.
    pub(crate) files: Vec<FileRead>,
    /// How far the offline build is, once it has said.
    pub(crate) build: Option<BuildProgress>,
}

/// One run, as the run list and the triggers carry it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct RunSummary {
    /// The run's identifier, which addresses its record.
    pub(crate) id: String,
    /// What started the run.
    pub(crate) trigger: Trigger,
    /// How the run ended.
    pub(crate) outcome: RunOutcome,
    /// When the run started, an RFC 3339 timestamp.
    pub(crate) started: String,
    /// When the run ended, an RFC 3339 timestamp.
    pub(crate) finished: String,
    /// How long the run took.
    pub(crate) duration_ms: u64,
    /// How many entries the run took.
    pub(crate) entries_taken: u64,
    /// How many entries it left behind for a reason other than the
    /// subscription.
    pub(crate) entries_skipped: u64,
    /// How many entries it left behind because the subscription does not name
    /// them.
    pub(crate) entries_not_subscribed: u64,
    /// How many staged items reached the server.
    pub(crate) activated: u64,
    /// How many local codes the activated release changed.
    pub(crate) revalidation_findings: u64,
    /// The import the run performs, when it is one.
    pub(crate) import: Option<ImportReport>,
    /// Everything that went wrong.
    pub(crate) errors: Vec<String>,
}

/// One entry a source offered and the run took.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct Taken {
    /// The entry's title in the feed.
    pub(crate) title: String,
    /// Where the run saw it: `feed` or `fhir-api`.
    pub(crate) origin: String,
    /// The version the entry carries.
    pub(crate) version: String,
    /// How many bytes it downloaded.
    pub(crate) bytes: u64,
    /// Whether the build left it in staging.
    pub(crate) staged: Option<String>,
    /// How taking it ended.
    pub(crate) outcome: RunOutcome,
    /// Why taking it failed, when it did.
    pub(crate) error: Option<String>,
}

/// What one source contributed to a run.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct SourceRun {
    /// The source's name in the service's configuration.
    pub(crate) source: String,
    /// How many entries the feed offered.
    pub(crate) entries_seen: u64,
    /// How many resources the source's FHIR API listed.
    pub(crate) api_entries_seen: u64,
    /// The entries the run took.
    pub(crate) taken: Vec<Taken>,
    /// The entries it left behind for a reason other than the subscription,
    /// one element each.
    pub(crate) skipped: Vec<serde_json::Value>,
    /// The entries it left behind because the subscription does not name
    /// them, counted per origin.
    pub(crate) not_subscribed: Vec<NotSubscribed>,
    /// What went wrong with this source.
    pub(crate) errors: Vec<String>,
}

/// How many entries of one origin the subscription does not name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct NotSubscribed {
    /// How many entries.
    pub(crate) entries: u64,
}

/// One answer the server gave a reload the activation asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct ReloadReply {
    /// The status the server answered.
    pub(crate) status: u16,
}

/// How the activation of a run ended.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct Activation {
    /// Whether the service activates by itself (`auto`) or waits for an
    /// activation (`manual`).
    pub(crate) mode: String,
    /// What reached the server, one element each.
    pub(crate) activated: Vec<serde_json::Value>,
    /// How many items stay staged.
    pub(crate) staged: u64,
    /// The server's answers to the reloads it was asked for.
    pub(crate) reloads: Vec<ReloadReply>,
    /// Whether the activation was rolled back.
    pub(crate) rolled_back: bool,
    /// Why the activation failed, when it did.
    pub(crate) error: Option<String>,
}

/// One local code a release changed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct Finding {
    /// The locally written resource that names the code: its type and its
    /// canonical, or its type and logical id (`ValueSet/x`).
    pub(crate) resource: String,
    /// The code system the code comes from.
    pub(crate) system: String,
    /// The code.
    pub(crate) code: String,
    /// What the release did to it: `inactive`, `absent` or
    /// `outside-value-set`.
    pub(crate) kind: String,
    /// The release the run activated for that system, when it activated one.
    pub(crate) release: Option<String>,
}

impl Finding {
    /// The resource type and the canonical or logical id the finding names,
    /// split.
    #[must_use]
    pub(crate) fn subject(&self) -> (&str, Subject<'_>) {
        if let Some((resource_type, canonical)) = self.resource.split_once(' ') {
            (resource_type, Subject::Canonical(canonical))
        } else if let Some((resource_type, id)) = self.resource.split_once('/') {
            (resource_type, Subject::Id(id))
        } else {
            (self.resource.as_str(), Subject::Id(""))
        }
    }
}

/// How a finding names its resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Subject<'a> {
    /// By its canonical URL.
    Canonical(&'a str),
    /// By its logical id.
    Id(&'a str),
}

/// What revalidating the deployment's own resources found.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct Revalidation {
    /// How many locally written resources it read.
    pub(crate) resources: u64,
    /// How many codes it checked.
    pub(crate) checked: u64,
    /// What it found, in the order it wrote them.
    pub(crate) findings: Vec<Finding>,
    /// Why it did not run, when it did not.
    pub(crate) skipped: Option<String>,
}

/// A release a run took out of the served set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct Stopped {
    /// The release's directory name.
    pub(crate) name: String,
    /// The code system it is counted under.
    pub(crate) system: String,
    /// Its version identifier.
    pub(crate) version: Option<String>,
}

/// One whole run record, in the elements a screen draws.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct RunRecord {
    /// The run's identifier.
    pub(crate) id: String,
    /// What started the run.
    pub(crate) trigger: Trigger,
    /// When the run started.
    pub(crate) started: String,
    /// When the run ended.
    pub(crate) finished: String,
    /// How long the run took.
    pub(crate) duration_ms: u64,
    /// How the run ended.
    pub(crate) outcome: RunOutcome,
    /// What each source contributed.
    pub(crate) sources: Vec<SourceRun>,
    /// How the activation ended.
    pub(crate) activation: Activation,
    /// What retention removed, one element each.
    pub(crate) retention: Vec<serde_json::Value>,
    /// What revalidation found.
    pub(crate) revalidation: Revalidation,
    /// How many entries the run took.
    pub(crate) entries_taken: u64,
    /// The import the run performs, when it is one.
    pub(crate) import: Option<ImportReport>,
    /// The release the run took out of the served set, when it stopped one.
    pub(crate) stopped: Option<Stopped>,
    /// Everything that went wrong.
    pub(crate) errors: Vec<String>,
    /// The record as the service sent it, for the download.
    #[serde(skip)]
    pub(crate) text: String,
}

/// One release the server reads.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct ServedRelease {
    /// Its directory name under the index root, which names it.
    pub(crate) name: String,
    /// The code system it is counted under: its edition, or its code system.
    pub(crate) system: String,
    /// Its version identifier.
    pub(crate) version: Option<String>,
    /// The release date the build recorded.
    pub(crate) release_date: Option<String>,
    /// How many bytes it holds.
    pub(crate) bytes: u64,
}

/// One staged item waiting for an activation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(default)]
pub(crate) struct Waiting {
    /// Where it came from: a source's name, or `import`.
    pub(crate) source: String,
    /// The lane that produced it: `index` or `resource`.
    pub(crate) lane: String,
    /// The canonical identifier of the content item.
    pub(crate) canonical: String,
    /// Its version identifier.
    pub(crate) version: String,
}

/// What the server reads and what waits in staging.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct Releases {
    /// The releases under the index root, by code system, newest first.
    pub(crate) served: Vec<ServedRelease>,
    /// The items staged and waiting for an activation.
    pub(crate) staged: Vec<Waiting>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record in the shape the sync service writes.
    const RECORD: &str = r#"{"id":"20261021T030000Z","trigger":"schedule",
        "started":"2026-10-21T03:00:00Z","finished":"2026-10-21T03:04:12Z","duration_ms":252000,
        "outcome":"ok","sources":[{"source":"nts","feed_url":"https://feed.example/atom",
        "entries_seen":412,"fhir_api_url":null,"api_entries_seen":0,"not_visible":[],
        "taken":[{"entry_id":"e1","title":"Synthetic findings 2026-10","origin":"feed",
        "canonical":"https://terminology.example/findings","version":"2026-10","category":"x",
        "lane":"rf2","bytes":3100000,"download_ms":10,"build_ms":20,"staged":null,"fixups":[],
        "outcome":"ok","error":null}],"skipped":[],"not_subscribed":[],"errors":[]}],
        "activation":{"mode":"auto","activated":[{"lane":"rf2","target":"/x","canonical":"c",
        "version":"v"}],"staged":0,"reloads":[{"status":200,"body":"{}"}],"rolled_back":false,
        "error":null},"retention":[],"revalidation":{"resources":12,"checked_resources":[],
        "checked":214,"findings":[{"resource":"ValueSet https://terminology.example/referral",
        "system":"https://terminology.example/findings","code":"NF-204","kind":"inactive",
        "release":"2026-10"},{"resource":"CodeSystem/colours","system":"s","code":"red",
        "kind":"absent","release":null}],"statement":"12 resources read, 1 finding",
        "skipped":null},"bytes_used":1,"bytes_staged":3100000,"entries_taken":1,"errors":[],
        "a_newer_element":true}"#;

    #[test]
    fn a_record_reads_what_a_screen_draws_and_keeps_going_past_a_newer_element() {
        let record: RunRecord = serde_json::from_str(RECORD).expect("the record parses");
        assert_eq!(record.outcome, RunOutcome::Ok);
        assert_eq!(record.trigger, Trigger::Schedule);
        assert_eq!(record.duration_ms, 252_000);
        assert_eq!(record.revalidation.findings.len(), 2);
        assert_eq!(
            record.activation.reloads.first().map(|reply| reply.status),
            Some(200)
        );
        let source = record.sources.first().expect("one source");
        assert_eq!(source.entries_seen, 412);
        assert_eq!(
            source.taken.first().map(|taken| taken.bytes),
            Some(3_100_000)
        );
    }

    #[test]
    fn a_finding_names_its_resource_by_canonical_or_by_id() {
        let record: RunRecord = serde_json::from_str(RECORD).expect("the record parses");
        let mut findings = record.revalidation.findings.iter();
        assert_eq!(
            findings.next().map(Finding::subject),
            Some((
                "ValueSet",
                Subject::Canonical("https://terminology.example/referral")
            ))
        );
        assert_eq!(
            findings.next().map(Finding::subject),
            Some(("CodeSystem", Subject::Id("colours")))
        );
    }

    #[test]
    fn an_outcome_or_trigger_this_console_predates_is_kept_as_other() {
        let summary: RunSummary =
            serde_json::from_str(r#"{"id":"a","outcome":"partial","trigger":"webhook"}"#)
                .expect("parses");
        assert_eq!(summary.outcome, RunOutcome::Other);
        assert_eq!(summary.trigger, Trigger::Other);
        let summaries: Vec<RunSummary> = serde_json::from_str(
            r#"[{"id":"b","trigger":"manual","outcome":"failed","errors":["the feed refused"]}]"#,
        )
        .expect("a run list parses");
        assert_eq!(
            summaries.first().map(|summary| summary.outcome),
            Some(RunOutcome::Failed)
        );
    }

    #[test]
    fn a_running_import_reads_its_steps_and_the_step_it_reached() {
        let summary: RunSummary = serde_json::from_str(
            r#"{"id":"i","trigger":"import","outcome":"running","import":{"file":"x.zip",
            "lane":"rf2","when":"stage","sha256":"ab","bytes":12,
            "steps":["upload","verify","build","stage"],"step":"build","release":null,
            "canonical":null,"version":null}}"#,
        )
        .expect("an import summary parses");
        assert_eq!(summary.trigger, Trigger::Import);
        assert_eq!(summary.outcome, RunOutcome::Running);
        let import = summary.import.expect("the import");
        assert_eq!(import.lane, ImportLane::Rf2);
        assert_eq!(import.when, When::Stage);
        assert_eq!(import.step, Step::Build);
        assert_eq!(
            import.steps,
            [Step::Upload, Step::Verify, Step::Build, Step::Stage]
        );
    }

    #[test]
    fn the_release_listing_reads_the_served_and_the_staged() {
        let releases: Releases = serde_json::from_str(
            r#"{"served":[{"name":"findings-2026-10","system":"https://terminology.example/findings",
            "version":"2026-10","release_date":"20261001","bytes":4096}],
            "staged":[{"source":"import","lane":"resource","canonical":"https://x.example/cs",
            "version":"1"}]}"#,
        )
        .expect("the listing parses");
        assert_eq!(
            releases.served.first().map(|served| served.bytes),
            Some(4096)
        );
        assert_eq!(
            releases.staged.first().map(|staged| staged.lane.as_str()),
            Some("resource")
        );
    }
}
