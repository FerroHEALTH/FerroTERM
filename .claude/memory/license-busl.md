---
name: license-busl
description: the project's own code is under the Business Source License 1.1 on FerroEHR's terms since 2026-09-04 (#221), after MIT, a first BUSL change (#147), and an Apache 2.0 interlude (#150); the open-format reader crates are MIT OR Apache-2.0 since 2026-12-12 (#1853), and scripts/checks/licences.sh holds the split
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: BUSL-1.1 -->

Licence history: MIT until 2026-09-03; BUSL 1.1 (#147) merged and was reverted for Apache 2.0 the same day (#150); on 2026-09-04 the owner asked, as priority 0, for BUSL 1.1 again "like what we have for FerroEHR" (#221): non-commercial production use is free, commercial production use needs a licence from the Licensor, hosted/managed/embedded services and for-fee distribution always need one, Apache 2.0 four years after each version. The LICENSE is FerroEHR's text with the Licensed Work renamed and clause (a) extended to terminology and code system content.

**Why:** the owner wants FerroTERM and FerroEHR under one licensing model; the earlier revert to Apache was undone.

**How to apply:** every header (`SPDX-License-Identifier: BUSL-1.1`), manifest, badge, page, image label, and crate LICENSE copy names BUSL-1.1, except the open crates. On 2026-12-12 the owner moved `rf2` (Apache 2.0 alone since #223), `sct-ecl`, `sct-scg`, `loinc`, `rxnorm-rrf`, `icd11`, `classification`, `gstandaard`, `labcodeset` and `dhd-thesaurus` to `MIT OR Apache-2.0` for future versions (#1853; earlier releases keep their licence): each says `license = "MIT OR Apache-2.0"`, ships `LICENSE-MIT` and `LICENSE-APACHE` and no BUSL `LICENSE`, and every header under it names the dual licence. The engine (`concept-graph`, `concept-store`, `designation-index`, `fhir-terminology`) stays BUSL-1.1. `scripts/checks/licences.sh` (with `--self-test`, called by `versions.sh`) holds the `OPEN` list and fails the dual licence outside it and BUSL inside it; contributions to those crates are under the dual licence and the relicensing grant to the Licensor still applies. `fhir-types` has been FerroBRIDGE's crate since 2026-09-12, #300. Licensor and copyright holder: Cadasto B.V. since 2026-10-05 (#700), and Cadasto also handles the business side, the commercial licence included (#702): every LICENSE copy, the README, the handbook licensing page, MAINTAINERS.md, GOVERNANCE.md and SUPPORT.md send commercial and business questions to info@cadasto.com or https://www.cadasto.com/contact/, never to the maintainer. The maintainer (Ruben Talstra) keeps the technical side: code, review, releases, issues, security reports. Related: [[crate-names-and-publishing]], [[release-cut-cadence]].
