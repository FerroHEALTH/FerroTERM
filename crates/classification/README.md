<!-- SPDX-FileCopyrightText: Cadasto B.V. -->
<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# classification

Statistical classifications read into one model.

Reads Classification Markup Language (ISO 13120: WHO ICD-10, the national
ICD-10 translations, ICPC-2), the NCHS ICD-10-CM tabular release, and the WHO
ATC/DDD index into one `Classification` model: classes of a declared kind, each
with one parent, labelled and annotated by rubric kind. The crate ships no
classification content.

## Where it sits

`classification` is one crate of [FerroTERM](https://github.com/FerroHEALTH/FerroTERM),
a pure-Rust FHIR terminology server for SNOMED CT, LOINC, and other clinical
code systems. The crates are published so other projects can reuse them; the
API is pre-1.0 and moves with the FerroTERM release train. Documentation:
<https://docs.rs/classification>.

## Licence

Licensed under either of the MIT License (`LICENSE-MIT`) or the Apache
License, Version 2.0 (`LICENSE-APACHE`), at your option, for every version
published from 2026-12-12 on; an earlier version keeps the licence it was
published under. Any Rust project can depend on it without a licence
conversation. Clinical terminology content (SNOMED
CT, LOINC, RxNorm, ICD, the Dutch national code systems) is licensed by its
publisher and is never part of this crate.
