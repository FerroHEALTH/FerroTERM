<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# CI/CD and supply-chain

No spec governs this: our own design, grounded in SLSA v1.0, OpenSSF, Sigstore,
and the OWASP GitHub Actions Security Cheat Sheet. The enforceable discipline is
`.claude/rules/ci-cd.md`; this document is the design and the rationale.

The foundation is stood up before product code so it is not an afterthought. It
is built to stay green on a pre-code repo: config/workflow/shell analysis runs
now; Rust and release lanes activate automatically when the workspace and tags
exist.

## The workflows

| Workflow | Does | Active |
|---|---|---|
| `ci.yml` (`lint` job) | `actionlint`, `zizmor --min-severity=low` over the whole of `.github/` (workflows, composite actions and `dependabot.yml`), `shellcheck` over tracked shell, the executable bit of every tracked `*.sh` with a shebang (#1751) and `hadolint`, one step each (#1189) | now |
| `ci.yml` (`guards` job) | every committed guard and self-test of the workflow tier, one step each under `!cancelled()`, so one failing guard still lets every other report; hosted runners are shared across the organisation, and one job waits for one runner where fourteen jobs waited for fourteen (#1189) | now |
| `ci.yml` (Rust lanes) | fmt, clippy `-D warnings`, nextest `--locked` + doctests, rustdoc `-D warnings`, `cargo deny` with no stale advisory exception (`advisory-exceptions.sh`) and every VEX statement's dependency path against the graph (`vex-reachability.sh`), MSRV (`cargo hack check --rust-version`), dependency-review (PR) | on workspace |
| `ci.yml` (`versions` step of `guards`) | `scripts/checks/versions.sh`, version-drift guard | now |
| `pr-guards.yml` | on a label change and on the completion of a pull request's CI run, re-runs the guard a label change made stale (`changelog-guard`, `crate-version-guard`) in the head commit's CI run, without waiting for that run | now |
| `scorecard.yml` | OpenSSF Scorecard, results published, SARIF → code scanning | now |
| `codeql.yml` | CodeQL: `actions` and `rust`, on a push to `main`, weekly, and on a pull request that changes `.github/workflows/`, `.github/actions/`, a `.rs` file or a Cargo file, a newer push cancelling the running analysis; never on a merge group (owner decision, 2026-11-25) | now |
| `sonar.yml` | SonarQube Cloud (advisory; `.claude/rules/ai-code-review.md`), on a push to `main` and weekly, never on a pull request or a merge group, a newer push to `main` cancelling the running analysis (owner decision, 2026-11-25) | now (sweep); coverage of the workspace tests and of the console under the browser journeys (`scripts/ui-e2e-coverage.sh`) |
| `release-build.yml` | reusable SLSA Build L3 lane: build + SBOM + keyless attest | on tag |
| `release.yml` | `v*` orchestrator: plan → draft → per-arch build → images by digest → vulnerability record → scan and tag → verify assets → publish last | on tag |
| `release-image.yml` | reusable SLSA Build L3 lane: the distroless static image from the attested musl binaries, pushed to GHCR by digest with provenance and SBOM attestations on the index and on each platform manifest | on tag |
| `scan-and-tag.yml` | reusable: both pushed digests scanned with Trivy (HIGH/CRITICAL with a fix, `trivy.yaml`), and only then tagged | on tag |
| `image-scan.yml` | weekly: the published `latest` images scanned with every `security/vex/` document as `--vex`, one tracking issue filed or updated on a finding | weekly |
| `ci.yml` (`vex` step of `guards`) | the Rust-advisory OpenVEX document regenerated from `deny.toml` and `security/vex/rust-advisories.toml` and diffed, every hand-written document well-formed (`scripts/checks/vex-advisories.sh`), and the release record's coverage check self-tested | always |
| `ci.yml` (`hadolint` step of `lint`) | `hadolint` over every `Dockerfile` in the tree, plus `docker/Dockerfile.sync` by name | now |
| `ci.yml` (`console-boundary` job) | the console's resolved dependency closure links no workspace crate (`scripts/checks/console-boundary.sh`) | on workspace |
| `ci.yml` (`no-client-in-server` job) | the server binary's resolved dependency tree carries no HTTP client outside `ferrohealth-smart`, `ferrohealth-usage-report` and `ferrohealth-server`, so its only outbound calls are the authorization server `[auth]` names, the usage report and the revocation fetch of an outbound TLS table (`scripts/checks/no-client-in-server.sh`) | on workspace |
| `ci.yml` (`addon-boundary` job) | only `app/ferroterm-sync` links an `addons/*` crate, and an add-on links the syndication client and the leaf crates the script names (`scripts/checks/addon-boundary.sh`, run with `--self-test` first) | on workspace |
| `ci.yml` (`tree-guards` step of `guards`) | every `scripts/vendor/*.sh` fetcher writes into the tree (`vendor-dests.sh`), every workspace member is named in the repo map and the architecture table (`repo-map.sh`), and every evidence citation in `docs/claims.md` resolves to a symbol or a test and names no line number (`claims.sh`), and every `https://ferroterm.eu/fhir/StructureDefinition/` canonical the Rust sources emit has its definition under `website/landing/fhir/StructureDefinition` (`extension-definitions.sh`) | always |
| `ci.yml` (`comment-style` step of `guards`) | the RFC 505 / RFC 1574 comment budgets over every hand-written `.rs` file (`scripts/checks/comment-style.sh --all`), the sweep the per-edit hook cannot give | now |
| `ci.yml` (`duplication` and `file-size` steps of `guards`) | the duplicated lines of the hand-written Rust held to `scripts/checks/duplication.count` by jscpd, and every hand-written file within 800 lines or its entry in `scripts/checks/file-size.list` (`.claude/rules/rust-style.md`, Code is written once); a fall passes, a rise fails | now |
| `ci.yml` (`bench-bars` job) | the four operations timed over a generated edition, each median compared to the claim in `bench/bars.json` (`scripts/checks/bench-bars.sh`) | on workspace |
| `fuzz.yml` | weekly: every parser a client or a release reaches, fed arbitrary bytes under `cargo-fuzz` on nightly (`fuzz/README.md`) | weekly |
| `ci.yml` (`tx-ecosystem` job) | the HL7 terminology ecosystem suite (`general` mode) against a release build through the FHIR Validator's `txTests`, gated by the committed pass list `conformance/tx-ecosystem/passing.txt` (`scripts/checks/tx-ecosystem.sh`) | on workspace |
| `tx-ecosystem-modes.yml` | the suite's other modes that CI may run (`conformance/tx-ecosystem/ci-modes.tsv`), each over content `scripts/checks/tx-ecosystem-mode.sh` fetches from its public source, checks against a pinned sha256 and deletes at the end of the run, gated by the mode's pass list and count; no artifact is uploaded, and the log carries only case names, counts, and each failing case's structure from `scripts/checks/tx-ecosystem-structure.sh` (the HTTP statuses, the issue codes, the parameter names and the element paths that differ, never a value of an answer, as WHO's ICD-11 licence 1.1 and 1.2.2 require), all held to the script's allow-list, self-tested in `guards`; a failed scheduled or dispatched run files an issue per mode and surface, or comments on the open one | weekly, on dispatch, and on a pull request that touches the suite's scripts or lists |
| `ci.yml` (`ui-e2e` job) | the console's browser journeys: the server, the console and the stub identity provider on loopback, driven by Chrome for Testing at the pinned release over WebDriver (`scripts/ui-e2e.sh`) | on workspace |
| `differential.yml` | weekly: the request sample of `conformance/differential/` answered by FerroTERM and by Snowstorm over the same licensed edition (`scripts/checks/differential.sh`), an issue filed on divergence | when `SNOMED_RF2_URL` and `SNOWSTORM_URL` are set |
| `pin-freshness.yml` | weekly: every pin no Dependabot ecosystem reads (the ECL grammar, the ecosystem test cases and the FHIR Validator, CLDR, UCUM, SCG, the R6 core package, Chrome for Testing, jscpd) compared with its newest upstream release by `scripts/checks/pin-freshness.sh`, one issue filed when a pin is behind; a pin held on purpose names its reason in `docs/VERSIONS.md` | weekly |
| `ratchet-tighten.yml` | daily: each ratchet guard (`duplication.sh`, `file-size.sh`, `stray-literals.sh`) run with `--update` on `main`, and one pull request opened or moved with only the lowered ratchet files; nothing when nothing fell | daily |

Dependabot (`github-actions` + `cargo`) keeps `uses:` SHAs (the workflows and
the composite action under `.github/actions`) and crate pins current.

## SLSA Build Level 3

L3 adds two guarantees over L2: builds are isolated from each other, and the
signing identity is not reachable by user build steps ("provenance is
unforgeable"). On GitHub-hosted runners this is achieved by putting the build
**and** its attestation in a **reusable workflow** (`release-build.yml`,
`on: workflow_call`). It runs on its own VM the caller cannot inject steps into,
so the Sigstore/Fulcio identity that signs names *that workflow*. Do not inline
the build+attest into a normal job; that is only L2.

Consumers verify provenance against the signer workflow:

```
gh attestation verify ferroterm-<tag>-<target>.tar.gz -R FerroHEALTH/FerroTERM \
  --signer-workflow FerroHEALTH/FerroTERM/.github/workflows/release-build.yml
```

We claim L3 by GitHub's builder isolation; we do not (yet) claim reproducible or
hermetic builds; those are separate SLSA tracks.

## SBOM and signing

Each release artifact carries: an embedded dependency list (`cargo auditable`
writes it into the binary's `.dep-v0` section), a CycloneDX SBOM
(`cargo cyclonedx`), and a `.sha256`. The provenance and the SBOM are signed
**keyless** via Sigstore (`actions/attest-build-provenance` and
`actions/attest-sbom`, `id-token: write`), so there is no long-lived key. A
"signed SBOM" here is the SBOM wrapped in a Sigstore DSSE bundle bound to the
artifact digest and signed by the pinnable workflow identity, verifiable with
`gh attestation verify`.

## The console

`app/ferroterm-console` is the FerroTERM Console, its own binary and image
(`ghcr.io/ferrohealth/ferroterm-console`), every page drawn on its server
with FerroUI 0.6. It is one crate built by `cargo build`: there is no
WebAssembly half, no site bundle and no Node in any lane, and the workspace
lanes build, lint and test it like any other crate. `scripts/checks/versions.sh`
fails when the Chrome for Testing pin of `docs/VERSIONS.md` and a workflow
drift apart.

The `ui-e2e` job proves what a reader sees. `scripts/ui-e2e.sh` builds the
server, the console (in release, the way the release lane builds it) and the stub identity
provider from `e2e/src/bin/stub_issuer.rs`, starts two servers, the provider
and two consoles on loopback, one console offering no sign-in and one signing
in at the provider, and runs the journeys against them with Chrome for Testing
and its chromedriver at the release `docs/VERSIONS.md` pins. On a developer
machine without them the script fetches that release into
`target/journey-tools` with `scripts/release/journey-tools.sh`, checked
against its pinned SHA-256. Every address is loopback, so no certificate is needed and no check
is turned off. The journeys
are plain `#[tokio::test]`s in `e2e/`, a crate the root manifest excludes:
`thirtyfour` depends on `serde_json` with `preserve_order`, and cargo unifies
features across one invocation, so holding it in the workspace would make the
test run write FHIR JSON in a key order the shipped server does not. The job
therefore also runs the formatting and clippy passes that crate would
otherwise miss.

The journeys run with FerroUI's script modules loaded, and the `no_script`
journeys run the same pages with every module refused through the
DevTools protocol, so a page that needs a script to work fails the merge.
The `reflow` journeys draw every screen at 320 CSS pixels and fail on a
sideways scroll (WCAG 2.2 SC 1.4.10).

A failing journey leaves the page it failed on: the harness writes a
screenshot and the whole document into `target/ui-e2e-failures`, and the job
uploads that directory as the `ui-e2e-failure` artifact.

On a tag, `release-console.yml` (called by `release.yml`) builds the console's
binary per architecture, attests it, and publishes
the multi-platform image from `docker/console/Dockerfile`, which copies what
the lane staged and compiles nothing. The terminology server's image carries
no user interface.

## The container image

`ghcr.io/ferrohealth/ferroterm` (`linux/amd64` and `linux/arm64`) is
`docker/Dockerfile`: the static musl binary copied root-owned onto
`gcr.io/distroless/static-debian13:nonroot`, pinned by index digest and bumped
by Dependabot. Distroless static brings `/etc/passwd`, `/tmp`, tzdata, and
ca-certificates for about 2 MiB and is itself keyless-signed; there is no shell
and no package manager. The user is the numeric `65532:65532` (the kubelet
refuses `runAsNonRoot` on a named user), the entrypoint is exec-form so the
binary is PID 1 and receives `SIGTERM` itself, and the `HEALTHCHECK` is the
binary probing its own `GET /health/readiness` (`ferroterm healthcheck`), since the base
has no shell or HTTP client and Kubernetes ignores the instruction anyway. The
root `.dockerignore`
denies everything but the staged `dist/` tree, so no source, vendored package,
or build output enters the context.

The image is built in its own reusable lane (`release-image.yml`) for the same
L3 reason as the binaries: the signing identity names that workflow and no
caller step can reach it. The release calls the lane twice, once for the
server image (`docker/Dockerfile`, `ferroterm` and `ferroterm-build`) and once
for the sync image `ghcr.io/ferrohealth/ferroterm-sync` (`docker/Dockerfile.sync`,
`ferroterm-sync` and `ferroterm-build`), both from the same musl tarballs. The lane downloads the two musl tarballs the binary
lane built in the same run, verifies each against `release-build.yml`'s identity
before extracting the binary, builds both platforms with no cache and BuildKit
`provenance: mode=max`, then attests with `actions/attest` and
`push-to-registry`: SLSA provenance for the index and for each platform manifest,
and one syft SPDX SBOM per platform manifest (syft reads the `cargo auditable`
dependency list inside the binary, so the SBOM names the crates). BuildKit's own
SBOM scanner is off; it would see a two-file filesystem. The lane finishes by
verifying its own output as a consumer would, and the release does not publish
without it.

The lane pushes the index by digest with no tag. The release's
`vulnerability-record` job then scans every image and the server's glibc
tarballs with every severity, unfixed findings included, and
`scripts/checks/vex-coverage.sh` refuses the release while a finding has no
judging statement under `security/vex/` (CRA Annex I Part I(2)(a));
the record, `ferroterm-<tag>-vulnerability-record.json`, and the raw Trivy
reports are release assets. `scan-and-tag.yml` then fails on any HIGH or
CRITICAL finding with a fix and only after that applies the tags, and the
release publishes only after both, so a refused release leaves no tag and no
published page. The weekly `image-scan.yml` scans the published images again
with the VEX documents applied (`security/vex/README.md`).

Tags are `<version>`, `<major.minor>`, and `latest` (skipped for a
pre-release); GHCR tags are mutable, so deploy by digest. Verify:

```
gh attestation verify oci://ghcr.io/ferrohealth/ferroterm:<version> \
  -R FerroHEALTH/FerroTERM \
  --signer-workflow FerroHEALTH/FerroTERM/.github/workflows/release-image.yml
gh attestation verify oci://ghcr.io/ferrohealth/ferroterm@<platform digest> \
  -R FerroHEALTH/FerroTERM --predicate-type https://spdx.dev/Document/v2.3
```

## OpenSSF

- **Scorecard** runs weekly and on push/branch-protection changes, publishing
  results. We earn the checks honestly: pinned dependencies (SHA-pinned `uses:` +
  Dependabot digest bumps), minimal token permissions, no dangerous-workflow
  patterns, branch protection, CodeQL (SAST + code scanning), Dependabot
  (dependency-update-tool), signed releases, a security policy. Two checks score
  low for a new solo repo by construction: **Maintained** (needs 90-day
  activity) and **Code-Review** (needs a second human); these are accepted, not
  chased.
- **Best Practices badge:** register at bestpractices.dev and fill the passing
  self-assessment (version control, unique versioning, issue tracker, license,
  basic docs, HTTPS, no known-unpatched vulns are already satisfiable). Silver
  and gold follow as the project matures; SLSA provenance + signed releases
  materially help the higher tiers.

## Rust supply chain

`cargo deny check` (advisories/licenses/bans/sources, subsumes cargo-audit),
`Cargo.lock` committed with every CI build `--locked`, MSRV verified with
`cargo hack check --rust-version`, and `dependency-review-action` blocking
vulnerable or license-incompatible new deps on PRs. `cargo-vet` and a `cargo-fuzz`
harness are maturity additions.

## GitHub hardening

Every `uses:` SHA-pinned; `permissions: {}` + least-privilege per job;
`persist-credentials: false`; no context interpolation in `run:`; no build cache
in publishing lanes. A `main` ruleset requires PRs, the `conclusion` status
check, and signed commits, blocks force-push and deletion, and merges through
GitHub's merge queue (squash, all-green grouping, up to 5 entries built at a
time). Releases are immutable (freeze on publish; recover with a new patch
version, never a retag).

## The merge queue

`main` takes every pull request through the merge queue
(<https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/managing-a-merge-queue>).
A pull request is armed with `gh pr merge <n> --auto`, which adds it to the
queue once `conclusion` is green; the queue sets the merge method itself and
refuses `--squash` and `--delete-branch`, and the repository deletes a merged
head branch on its own. The queue builds each entry on top of the entries
ahead of it, so the strict up-to-date policy is off and no pull request needs
a rebase just because another one merged first.

`ci.yml` runs on `merge_group`, and the `conclusion` job reports on the queued
commit. The jobs that read a pull-request payload (`changelog-guard`,
`dependency-review`) skip on a merge group: each pull request passed them on
its own before it joined the queue, and `conclusion` counts a skip as a pass.
`crate-version-guard` runs in the merge group too, against the queue base, so
a crate line at or below its crates.io release, or below the queue base,
fails before it merges; the line steps once per publish, so entries ahead
that share an unpublished version do not fail the ones behind them.
`cargo-semver-checks` judges the public APIs on the pull request (#1208).

The merge-group run is light (owner, 2026-11-25): the pull request already
ran the full suite on the same change, and queues of about ten entries fell
out at the 60-minute check timeout when every group ran it again. In a merge
group `ci.yml` runs `lint`, `guards`, `rustfmt`, `cargo-deny`, `clippy`, the boundary
and token guards, the crate-version guard, and `test` in smoke mode: it
compiles every test target of the workspace with every feature in the dev
profile and runs only the unit tests (`--lib --bins`), with no integration
suite or doctest run. The compile stays in the queue: two pull requests
that each passed alone can break a test binary together, and clippy runs
there for the same reason (owner decision 2026-12-09, #1835, after two pull
requests that each passed clippy put a lint failure on FerroEHR's `main`).
Rustdoc, msrv, the
publish dry run, the bench bars, the tx-ecosystem pass list, the console
journeys, the quickstart and the performance gate are skipped at job level,
so they start no runner, and run on the pull request and on every push to
`main`. `conclusion` keeps its name and reads a skipped lane as a pass, so
it judges the merge group on the light set and the pull request on the full
one. The fuzz and differential lanes never ran in a merge group. No gate is
weakened: the thresholds, the phases and the retry rule are the same, and
only the event a lane runs on changes. A regression two pull requests cause
only together surfaces on the push to `main`, and its fix is a follow-up
pull request. No specification governs this: our own design.

The pull-request trigger lists `opened`, `synchronize` and `reopened` only, so
a commit gets one CI run: a label event would start a second run on the same
commit, the concurrency group would cancel the first, and its `conclusion`
would report a failure. The guards read their escape labels from the API when
they run. `pr-guards.yml` listens for `labeled` and `unlabeled` and for the
completion of a pull request's CI run (`workflow_run`), and re-runs a guard
whose label changed after the guard job started when the labels now flip its
verdict, which re-runs `conclusion` with it
(<https://docs.github.com/en/rest/actions/workflow-runs#re-run-a-job-from-a-workflow-run>).
It never waits for CI: on a label event while the CI run is in flight it
exits, and that run's completion starts it again, so it holds a runner for
seconds (#1224). The `workflow_run` job runs main's copy with a write token,
checks nothing out and reads the pull request through the API only.

## Owner actions (one-time, cannot be scripted)

- `main` ruleset: require PR + the `conclusion` status check, **require signed
  commits**, block force-push + deletion, merge queue on (squash, `ALLGREEN`).
- Enable: code scanning, secret scanning + push protection, Dependabot
  alerts/updates, artifact attestations. (Immutable releases: already enabled.)
- Add the `SONAR_TOKEN` repository secret, for the SonarQube Cloud project
  `FerroHEALTH_FerroTERM` in the organization `ferrohealth`. (Done.) Keep
  SonarCloud **Automatic Analysis OFF** (done) so CI-based analysis is
  authoritative.
- Register the project at bestpractices.dev; add the returned badge to the
  README.
- Run `scripts/gh/migrate-fields.sh apply` and `verify`, then
  `scripts/gh/labels.sh`, to move the tracker onto the organisation's issue
  types and fields and converge the label taxonomy.
- The "FerroTERM Roadmap" organisation project: the built-in workflows
  (auto-add, closed to Done, reopened to Todo) are set in the project UI.

## Sources

SLSA v1.0 <https://slsa.dev/spec/v1.0/levels> · GitHub artifact attestations
<https://docs.github.com/actions/security-guides/using-artifact-attestations-and-reusable-workflows-to-achieve-slsa-v1-build-level-3>
· SBOM CycloneDX <https://cyclonedx.org/> · `cargo-auditable`
<https://github.com/rust-secure-code/cargo-auditable> · OpenSSF Scorecard
<https://securityscorecards.dev/> · Best Practices <https://www.bestpractices.dev/>
· Sigstore cosign <https://docs.sigstore.dev/cosign/> · cargo-deny
<https://embarkstudios.github.io/cargo-deny/> · OWASP GHA Cheat Sheet
<https://cheatsheetseries.owasp.org/cheatsheets/GitHub_Actions_Security_Cheat_Sheet.html>
· zizmor <https://docs.zizmor.sh/>
