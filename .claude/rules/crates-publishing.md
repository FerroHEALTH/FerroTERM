---
paths: ["crates/**", "scripts/release/**", ".github/workflows/publish-crates.yml"]
---

<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# Published crates discipline (crates.io)

The `crates/*` members are published on crates.io under plain names
(`rf2`, `concept-graph`, `concept-store`, `designation-index`,
`sct-ecl`, `sct-scg`, `fhir-terminology`, `loinc`, `classification`, `dhd-thesaurus`,
`gstandaard`, `labcodeset`, `icd11`, `rxnorm-rrf`; the owner's decision on
#164, 2026-09-03, `labcodeset` added 2026-09-04, `sct-scg` added 2026-09-23
and published once by hand first, because the lane cannot create a new
crate) so other projects can depend on them. The server (`app/*`), the tools
(`tools/*`), and the add-ons (`addons/*`) are never published.
`crates/terminology-syndication` (the owner's decision, 2026-09-23) and
`crates/ferroterm-problem` (#981, the problem document of the two services)
are the `crates/*` members that are not published either: each says
`publish = false` with its `# NOTE: unpublished:` reason and sits outside the
`CRATES` list, while its version still moves with the lockstep line because
it lives under `crates/*`. The open-format reader crates (`rf2`, `sct-ecl`,
`sct-scg`, `loinc`, `rxnorm-rrf`, `icd11`, `classification`, `gstandaard`,
`labcodeset`, `dhd-thesaurus`) are MIT OR Apache-2.0 (the owner's decision of
2026-12-12, for versions published from then on; `rf2` was Apache 2.0 alone
since #223), so any Rust project can use them; each ships `LICENSE-MIT` and
`LICENSE-APACHE`. The engine (`concept-graph`, `concept-store`,
`designation-index`, `fhir-terminology`) and every unpublished member stay
BUSL-1.1 with the root `LICENSE`. `scripts/checks/licences.sh` holds the
open list. `fhir-types` left this line with the FHIR
model (#300) and is published by the FerroBRIDGE repository. Published versions are immutable, so version
hygiene is a hard rule, machine-enforced by the `crate-version-guard` CI job
and the push hook `.claude/hooks/crate_version_bump_guard.sh`.

## Two version lines

- **The product version** is the workspace `version` in the root `Cargo.toml`
  (the server, the tools, the release tag `vX.Y.Z`).
- **The crate line** is the `version` in each `crates/*/Cargo.toml`, the same
  `0.x` in every member and in every internal requirement in the root
  `[workspace.dependencies]` table. It never adopts the product version or a
  spec version; it is the crates' own SemVer line.

## The bump rule: Cargo SemVer

The crate line follows The Cargo Book, "SemVer Compatibility"
(<https://doc.rust-lang.org/cargo/reference/semver.html>), and nothing
else decides the step. While the line is `0.y.z`, a change in `y` is the
major release and a change in `z` the minor one, because "only changes in
the left-most non-zero component are considered incompatible". The judge is
`cargo-semver-checks` (<https://github.com/obi1kenobi/cargo-semver-checks>),
pinned in `docs/VERSIONS.md` and run by `scripts/checks/semver.sh`. It runs
every lint (`--release-type patch`) and names the level the change needs, and
the step from the baseline must reach that level: left to infer the release
type from the step, the judge skips every lint the step allows, which on a
step in `y` is all of them.

- **A PR that changes any packaged content of any `crates/*` member leaves
  the crate line above its newest release on crates.io.** The line steps
  once per publish, not once per merge (owner decision 2026-11-28, the rule
  FerroBRIDGE took in its #2382): when `main` already holds an unpublished
  version above the release, the PR keeps it and bumps nothing; when `main`
  is at the released version, the PR takes the step. A version names what one
  publish uploads, so the version that must never carry two contents is the
  published one, and sibling PRs no longer conflict on every manifest and
  lock. The release is the newest stable, unyanked version of any published
  member on the crates.io sparse index. Packaged content is what the crate's `include`
  ships: `src/**`, `data/**`, `README.md`, `LICENSE`, and `Cargo.toml`. Tests,
  benches, `CLAUDE.md`, and the vendored grammar are not packaged and need no
  bump. A root `[workspace.dependencies]` entry a published member consumes
  is packaged content too, because `cargo package` renders the concrete
  requirement; one only `publish = false` members consume is not.
- **The step, measured from the release, answers the change.** A change that keeps every public API
  compatible moves the patch (`0.1.148` to `0.1.149`). A breaking change
  moves the minor at patch 0 (`0.1.148` to `0.2.0`). Moving a public
  dependency (`fhir-types`, `ferrobridge-term`, `ferrohealth-*`, or a sibling
  whose types a published API exposes, `scripts/checks/lib/public-deps.sh`)
  to another compatibility line is a breaking change the judge cannot see,
  so it moves the minor too. A minor step with no breaking change, and a
  minor step past the next one, are steps SemVer allows and pass.
- **The judge runs twice.** The `crate-version-guard` job runs
  `cargo semver-checks check-release` on every pull request that changes
  packaged content, for each of the published crates: against the target
  branch (`--baseline-rev`) while it sits at the release, and against the
  release itself while the target branch holds an unpublished version, since
  the change is part of the step the next publish carries. The release plan
  (`check_crate_semver` in `scripts/release/plan.sh`) runs it against each
  crate's newest release on crates.io before any upload. Each run judges
  the default feature selection and `--only-explicit-features`, what a
  dependent built with `default-features = false` compiles against.
- **Bumps are lockstep:** every member's `version` and every internal
  requirement move to the same new version in one sweep, and `Cargo.lock` is
  refreshed in the same PR (`cargo update -w`). One shared line moves
  together, so a break in one crate moves the minor of all of them. A PR
  that needs a larger step than the unpublished version `main` holds (a
  break over an unpublished patch) moves the line again, still one step from
  the release. The guard fails a line at or below its release, a line below
  `main`'s, a split line, a stale lock, a minor step that keeps a patch, a
  patch step under a public dependency that moved to another line, and an
  index it cannot read.
- Escape: the `no-crate-bump` PR label, only when the diff provably alters no
  packaged bytes. Locally, `FERROTERM_SKIP_CRATE_BUMP_GUARD=1 git push`.
- The published sequence steps once per publish, so gaps are rare and
  normal. Publishing different content under an existing version is what is
  forbidden, and crates.io refuses it.

## The publish lane is per crate, resumable, and verified

`scripts/release/publish-crates.sh` (`publish` / `verify` / `version` /
`order` / `self-test`) uploads the members one at a time in dependency order,
waits before each upload until every published sibling it depends on is on
the crates.io sparse index at the crate-line version (bounded, exit 4 when it
never shows), counts "already exists" as done, and reads the registry back
before reporting success. Two lanes call
it: the `crates` leg of `release.yml` on a `v*` tag (the primary path, paused
by the `crates-io` environment's required reviewer) and `publish-crates.yml`
on a manual dispatch (a dry run by default; `publish = true` is the recovery
path). Both authenticate with crates.io Trusted Publishing (OIDC through
`rust-lang/crates-io-auth-action`); no long-lived crates.io token exists in
the repository. Neither lane restores a build cache (`ci-cd.md`).

## Owner steps (once per crate, and once for the environment)

1. The first-ever version of a crate cannot use Trusted Publishing: the owner
   runs `cargo login` locally and `scripts/release/publish-crates.sh publish`
   from the merged `main`, with `scripts/release/publish-crates.sh verify`
   after it.
2. On crates.io, each crate's Settings, Trusted Publishing: two GitHub entries,
   repository owner `FerroHEALTH`, repository `FerroTERM`, workflow
   `release.yml` and workflow `publish-crates.yml`, environment `crates-io`.
3. The `crates-io` GitHub environment carries the owner as required reviewer.

## Before publishing: the C-STABLE adjudication

`reliability.md` deviates from C-STABLE while the crates are unpublished. The
pre-1.0 dependencies that appear in a published crate's public API (`redb`,
`roaring`, `fst`, `winnow`, `logos`, `jiff`) are adjudicated on #164 before the
first publish, and again whenever the line graduates past `0.x`.

## The one published list

The `CRATES` array in `scripts/release/publish-crates.sh` is the published
list. It names the members and nothing else: the script derives the upload
order from `cargo metadata` (`publish-crates.sh order` prints it), and the
`publish-dry-run` CI job runs its offline `self-test`.
`scripts/checks/versions.sh` reads it: a `crates/*`
member in the list needs README, LICENSE, `publish = true`, and the lockstep
version; a member outside it must say `publish = false` and carry a
`# NOTE: unpublished: <reason>` line in its manifest. A name in the list with
no member, or a member in neither state, fails the check.
