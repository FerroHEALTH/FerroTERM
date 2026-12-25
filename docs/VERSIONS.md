<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

# Pinned version matrix

The single source of truth for every version pin in FerroTERM. If this file and a
config file (`Cargo.toml`, `rust-toolchain.toml`, a vendored package's
`PROVENANCE.md`, `CITATION.cff`) disagree, that is drift: fix it, do not let
either silently win. `scripts/checks/versions.sh` enforces the cross-file
agreement it can, and skips (loudly) what does not exist yet in this
discovery-phase repo. `scripts/checks/pin-freshness.sh`, run weekly by
`.github/workflows/pin-freshness.yml`, compares every pin no Dependabot
ecosystem reads with its newest upstream release and opens one issue when a
pin is behind; a pin cell that ends in `held: <reason>` stays behind on
purpose.

## Product and citation version

- The product version is the workspace `version` in the root `Cargo.toml`
  (inherited by the server and the tools), currently **0.1.1**.
- `CITATION.cff` `version` tracks it exactly. The version guard fails if they
  disagree once `Cargo.toml` exists.

## Crate line (crates.io)

- The `crates/*` members carry their own lockstep version in each member's
  `Cargo.toml` and in every internal requirement of the root
  `[workspace.dependencies]` table; `scripts/release/publish-crates.sh version`
  prints the current value. It moves with the crates'
  packaged content (`.claude/rules/crates-publishing.md`), never with the
  product version, by the step The Cargo Book's SemVer chapter asks for: the
  patch for a compatible change, the minor at patch 0 for a breaking one.
  `scripts/checks/crate-version-guard.sh` enforces the bump, its SemVer class
  and the lockstep, `scripts/checks/semver.sh` runs `cargo-semver-checks`
  (pinned under CI tools below), and `scripts/checks/versions.sh` checks the
  members' metadata (README, LICENSE, `publish = true`).

## Language and runtime

| Item | Pin |
|---|---|
| Rust toolchain | 1.100.1 (stable, pinned in `rust-toolchain.toml`) |
| Edition | 2024 |
| Cargo resolver | 3 |
| MSRV | 1.99 (`rust-version` in the root `Cargo.toml`, checked by `cargo hack check --rust-version`); the toolchain is the newest stable Rust release and the MSRV the toolchain minus one minor release, the rule every FerroHEALTH repository follows; an MSRV is only ever raised |
| Container base image | `gcr.io/distroless/static-debian13:nonroot@sha256:d62067879de890a1def9da0e7766b7d20810a5e5555cef8506b752437d7a3e88` (`ca-certificates` 20250419+deb13u1), the `FROM` of `docker/Dockerfile`, `docker/Dockerfile.sync` and `docker/console/Dockerfile`, and each one's `org.opencontainers.image.base.name` label without the digest |
| Caddy | 2.11.9 (`caddy:2.11.9-alpine@sha256:003a97808e781aa9f7e75cc2f43d34d461099031faf5e20faefb9f61126836f0`, Apache License 2.0; the proxy that ends TLS in `compose.caddy.yaml`) |

## openEHR: n/a

FerroTERM is a FHIR/SNOMED project; it has no openEHR pins, and this stays
true now that it serves an archetype's local terminology. It ingests the FHIR
resources a producer derives from an archetype and reads no openEHR artefact,
which is the scope decision recorded on #445 (`docs/terminologies.md`, openEHR
archetype terminology). The one openEHR document cited anywhere is the
Archetype Object Model 2 specification §3.2, for the archetype id a producer
mints a canonical from, and it is cited rather than pinned.

## FHIR

The FHIR model is the `fhir-types` crate: generated from the machine-readable
HL7 FHIR packages and published by the FerroBRIDGE repository
(<https://github.com/FerroHEALTH/FerroBRIDGE>), which vendors and pins those
packages. FerroTERM consumes the crate from crates.io like any other
dependency, so no HL7 package is vendored here and a change to the model is
requested on that repository's tracker.

| Package | Pin | Notes |
|---|---|---|
| `fhir-types` | 0.10.0 | from crates.io; the requirement lives in the root `Cargo.toml` `[workspace.dependencies]` |

The requirement is a caret, so a later 0.4.x release resolves into `Cargo.lock`
by itself. `scripts/checks/versions.sh` fails when the row above, the root
requirement, and the lock disagree, so a new FHIR model reaches the build only
in a change that moves the pin with it.

The fuzz crate is its own Cargo workspace with its own manifest and lock, so
the root requirement does not reach it. `scripts/checks/fuzz-pins.sh` fails
when `fuzz/Cargo.toml` requires `fhir-types`, or any other crate the root
`[workspace.dependencies]` names, at another version, and when `fuzz/Cargo.lock`
holds other than one `fhir-types` or a version the root lock does not hold.

| Item | Pin |
|---|---|
| FHIR R6 terminology bundles | 6.0.0-snapshot1 (the `hl7.fhir.r6.core` package `crates/fhir-terminology/data/fhir/r6/` is generated from, the R6 package FerroBRIDGE pins; it follows the `r6` model of `fhir-types` 0.10.0, so the surface, the model and the bundles name one package) |

## SNOMED CT / ECL

| Item | Pin |
|---|---|
| ECL | 2.3 (the tag of the official grammar repository; `ECL.g4` and the example corpus vendored under `crates/sct-ecl/vendor/` by `scripts/vendor/ecl-grammar.sh`) |
| SCG | 23d3812cf17ac8459fc9f1a0068041b95bacd3e1 (the commit of the official `IHTSDO/SNOMEDCT-Languages` repository, which publishes no tags; the normative Compositional Grammar ABNF and the example corpus vendored under `crates/sct-scg/vendor/` by `scripts/vendor/scg-grammar.sh`) |
| SNOMED CT content | **not pinned in-repo**: licence-gated, bring-your-own RF2 (International edition); the loaded edition+version is a runtime/deployment fact (`.claude/rules/snomed-terminology.md`) |

## Registry data

`scripts/vendor/registries.sh` reads these two pins and vendors the data
under `crates/fhir-terminology/data/`. The IANA Language Subtag and Media
Types registries have no release to pin: the script reads them as
published, and `PROVENANCE.md` records the registry File-Date and the fetch
date.

| Item | Pin |
|---|---|
| Unicode CLDR | 49.0.0 (the release tag of `unicode-org/cldr-json`; the English territory names and the ISO 3166-1 code mappings behind the ISO 3166 code system) |
| UCUM | v2.3 (the release tag of `ucum-org/ucum`; `ucum-essence.xml` and its licence behind the UCUM code system, the bytes FerroBRIDGE pins) |

`scripts/vendor/tho.sh` reads this pin and vendors the HL7 Terminology
resources under `crates/fhir-terminology/data/tho/`.

| Item | Pin |
|---|---|
| HL7 Terminology (THO) | 7.5.0 sha256 1da3004587602c3f5120061abc2309fef1f96668a477a9964354fa9af6fa6e60 (the `hl7.terminology.r4` package tarball; `ValueSet-Languages.json`, the common languages an expansion of all of BCP 47 returns) |

`scripts/vendor/hl7v2.sh` reads that pin and these two, and writes what the
server image carries for HL7 version 2 under `share/hl7v2/`.

| Item | Pin |
|---|---|
| HL7 v2-to-FHIR guide | 1.0.0 sha256 49004948e7589ccc663b3df89f831b3cbf4c2dd1ef67c859633dd50cc81581a0 (the `hl7.fhir.uv.v2mappings` package tarball, CC0 1.0; its maps of a table) |
| FerroBRIDGE table 0202 corrections | 824267b4a654c0d76d8d225e3900070b5d7134b0 (the commit whose `terminology/hl7v2-values/` holds the two maps) |

`scripts/vendor/openehr-states.sh` reads this pin and writes openEHR's
instruction states, with FerroTERM's maps from them to FHIR, into two packages
below `share/hl7v2/`.

| Item | Pin |
|---|---|
| openEHR terminology component | cec544c91c1fbe4f0887b591e93aaea97e1a95ef (the commit of `openEHR/specifications-TERM`, release 3.1.0, CC BY-SA 3.0; its FHIR code system `instruction_states`) |

`scripts/vendor/fhir-published.sh` reads these pins and vendors the published
resources the console's editors are tested over, under
`app/ferroterm-console/tests/fixtures/published/`.

| Item | Pin |
|---|---|
| hl7.fhir.r4.core (published resources) | 4.0.1 sha256 ebd7731df7d36b5b7d39d5fb6c9d77b44bb7fe5742f1a2e87f164738c3289d44 (the package tarball, CC0 1.0) |
| hl7.fhir.r4b.core (published resources) | 4.3.0 sha256 56ade6affa774053e8e514d480944568705d93d9252e264888ee224907fe40e7 (the package tarball, CC0 1.0) |
| hl7.fhir.r5.core (published resources) | 5.0.0 sha256 74b27cd1bfce9e80eaceac431edf230b0945a443564fbf5512f82e5fa50a80d4 (the package tarball, CC0 1.0) |
| hl7.fhir.r6.core (published resources) | 6.0.0-snapshot1 sha256 c67aad1c83851aa7702f10a210f9e0e2c9fb0a54dcd43fd0826296dc6a175f59 (the package tarball, CC0 1.0) |

## Usage report contract

| Item | Pin |
|---|---|
| FerroPULSE report v2 | f83df34cc968f5e0f916834508336c8eeb4c9e41 (the commit of the private `FerroHEALTH/FerroPULSE` repository; the report envelope v2 JSON Schema and its examples vendored under `app/ferroterm-server/tests/fixtures/ferropulse/` by `scripts/vendor/ferropulse-schemas.sh`) |

## Rust dependency pins

The authoritative, fully-pinned third-party crate set lives in the root
`Cargo.toml` `[workspace.dependencies]`. This file
does not duplicate crate versions; on any discrepancy, the manifest wins. Add a
dependency to a crate with `dep.workspace = true`. The one crate this file also
names is `fhir-types` above, because it carries the served FHIR model and its
version is a conformance fact, not a build detail.

## Console toolchain

The console (`app/ferroterm-console`) is a Laravel for Rust app with Inertia
and React, drawn with FerroUI's `@ferrohealth/ui`, pinned exactly and moved in
lockstep with every FerroHEALTH console (`.claude/rules/console-ui.md`).
`npm ci` installs what `app/ferroterm-console/package-lock.json` locks; the
rows below are the pins a person moves by hand. Playwright's browser is the
Chromium build its locked release names, installed in the `console` job of
`ci.yml`. `scripts/checks/versions.sh` reads each pin back from the file its
row names.

| Item | Pin | Repeated in |
|---|---|---|
| Laravel for Rust (`laravel-rust`) | `=0.5.0` | `Cargo.toml` |
| FerroUI (`@ferrohealth/ui`) | `0.35.5` | `app/ferroterm-console/package.json` |
| Node.js | `26.15.0` | `app/ferroterm-console/.node-version` |
| Playwright | `1.66.1` | `app/ferroterm-console/package.json` |

## CI tools

The CI tools a workflow installs (zizmor, actionlint, shellcheck and the
cargo tools) are pinned in the workflow step that runs them. The clone
detector of `scripts/checks/duplication.sh` (#950) also runs on a developer
machine, so its pins live here and the guard reads them from this table,
and so does the SemVer judge of the published crates (`scripts/checks/semver.sh`):
the release, the official image of that release by digest, and the sha256 of
each release archive `scripts/checks/duplication.sh --install` fetches into
`target/tools/` for a machine with neither the binary on `PATH` nor docker
or podman. The guard refuses a binary that answers another version. Bumping
jscpd moves every row together, plus a fresh `--update` of the count when
the new release counts differently.

| Tool | Pin | Read by |
|---|---|---|
| `jscpd` | `5.4.3` (release v5.4.3 of github.com/kucherenko/jscpd, 2026-11-08) | `scripts/checks/duplication.sh` |
| `jscpd image` | `ghcr.io/kucherenko/jscpd:5.4.3@sha256:6f3d337cd70dce3561e5569b9c59d29adec815fc7d17ad7590012b6936e7eb7a` | `scripts/checks/duplication.sh` (docker, podman) |
| `jscpd darwin-arm64` | `e119c4c5388118ad348a799c478589f7ad0fa707c0b7c819d6febc94f6f98522` (`jscpd-darwin-arm64.tar.gz`) | `scripts/checks/duplication.sh --install` |
| `jscpd darwin-x64` | `7e5b81a0b30f1d261bf9cd8d8e72be43f0ce55a54a9374f1111123bb29362362` (`jscpd-darwin-x64.tar.gz`) | `scripts/checks/duplication.sh --install` |
| `jscpd linux-x64` | `291452d6005e3fa17b531552bf76f87ff85bc4ae31533e0c17a7997f84079868` (`jscpd-linux-x64-musl.tar.gz`) | `scripts/checks/duplication.sh --install` |
| `jscpd linux-arm64` | `f363875348817f8e999ca090266b1265ba29322d6b5d1f6280aa0d136ab1ca9e` (`jscpd-linux-arm64-musl.tar.gz`) | `scripts/checks/duplication.sh --install` |
| `cargo-semver-checks` | `0.52.0` | `scripts/checks/semver.sh --pin`, which the `crate-version-guard` job of `ci.yml` and the `plan` job of `release.yml` install through `taiki-e/install-action`; the version FerroBRIDGE, FerroSYS, FerroSMART and FerroAUDIT pin |
| `cargo-deny` | `0.22.3` | the `cargo-deny` job of `ci.yml`, through `taiki-e/install-action` with `fallback: none`: the newest version the manifest of the pinned action lists, which `scripts/checks/pin-freshness.sh` reads; `scripts/checks/versions.sh` holds the workflow to this row |

Trivy is the one CI tool pinned outside its workflow step: every workflow
that scans (`release.yml`, `scan-and-tag.yml`, `image-scan.yml`) sets
`TRIVY_VERSION`, and `scripts/release/install-trivy.sh` installs that
version from the GitHub release tarball `trivy_<version>_Linux-64bit.tar.gz`,
checked against the sha256 the script pins for it (#1089). The guard fails a
`TRIVY_VERSION` the workflows disagree on, or one the script pins no sha256
for; a bump adds the version's row to the script, read from the release's
`trivy_<version>_checksums.txt`.

## GitHub Actions pins

Every `uses:` in `.github/workflows/**` is pinned to a full commit SHA with a
trailing `# vX.Y.Z` comment (`.claude/rules/ci-cd.md`); Dependabot bumps them.

## Conformance suite

| Item | Pin |
|---|---|
| HL7 terminology ecosystem test cases | `HL7/fhir-tx-ecosystem-ig` at `c624672a3da966a7e6031e3de02febb901b5051a` (test cases 1.12.0), with the corrections and cases its CHANGELOG lists as unreleased, `tests/` only. The requirements are cited by their unversioned page (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>): the versioned path does not resolve, and this table is where the version is pinned. |
| FHIR Validator (`txTests` runner) | 7.0.10, `validator_cli.jar` sha256 `ffbde7e60e6a949a0bc6f73461732f06f47fad96e2df13bd95094c83e5143e37` |

Both pins live in `scripts/checks/tx-ecosystem.sh`; the pass list is
`conformance/tx-ecosystem/passing.txt`.

## Family scripts

Scripts another FerroHEALTH repository owns, vendored here verbatim
(FerroHEALTH/FerroSYS#584). A row pins a copy to its master: the repository
that holds the master at the same path, the master commit, and the sha256 of
the file there; a path ending in `/` pins every file of that directory
through one digest. CI runs `scripts/checks/family-scripts.sh --check`,
which fails when a copy's sha256 differs from its pin, and
`scripts/checks/pin-freshness.sh` reports a pin behind its master's newest
commit as stale. Never fix a copy in place: fix the master, then run
`scripts/checks/family-scripts.sh` to re-vendor every pinned copy and move
its pin.

| Script | Master | Pin |
|---|---|---|
| `scripts/checks/badge-logos/` | `FerroHEALTH/FerroSMART` | commit `0203d3fa8ac33fca5d1e3874550cfd2d22480ae1`, sha256 `2043758345e2057796c3b91ee351fa6aa57d6712fbe6b0c1927e0802a85cf919` |
| `scripts/checks/family-scripts.sh` | `FerroHEALTH/FerroSYS` | commit `99904d7ee58189b9ebe5125e692ceb75fc64eb26`, sha256 `8afedc093f3d50f1c1a63b3f9bf00d90b9da3d2b6034014ce39200ebc160cae2` |
