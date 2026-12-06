// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! An empty required postcoordination axis of an ICD-11 code, over the
//! testkit's synthetic linearization: valid, with one warning per stem.
//!
//! The rule is the terminology ecosystem suite's (`tests/icd-11/doco.txt` at
//! `54ae123`, decided 2026-11-17, and the `cs-validate-*required-axis-empty`
//! cases): `requiredPostcoordination` means strongly encouraged, the warning
//! names the stem as written with its own `&` qualifiers, a `/` member fills
//! an axis of the root only, and a member written twice is warned about once.

use std::sync::Arc;

use ferroterm_testkit::icd11::{CHOLERA, OTHER_VIBRIO, write_artifacts};
use fhir_terminology::icd11::Icd11Provider;
use fhir_terminology::operations::Invocation;
use fhir_terminology::operations::validate_code::{ValidateCodeInput, validate_code};
use fhir_terminology::provider::CodeSystemProvider;
use fhir_terminology::registry::Registry;

const MMS: &str = "http://id.who.int/icd/release/11/mms";

/// The short codes the testkit gives `CHOLERA`, `OTHER_VIBRIO` (whose
/// `hasCausingCondition` is required) and `SEPSIS`.
const CHOLERA_CODE: &str = "1A00";
const OTHER_VIBRIO_CODE: &str = "1A01";
const SEPSIS_CODE: &str = "1G40";

fn mms() -> (tempfile::TempDir, Icd11Provider) {
    let dir = tempfile::tempdir().expect("tempdir");
    write_artifacts(dir.path()).expect("builds");
    let mms = Icd11Provider::open(&dir.path().join("mms")).expect("opens mms");
    (dir, mms)
}

/// The advisories of `code`, located and spelled as written.
fn advisories(mms: &Icd11Provider, code: &str) -> Vec<String> {
    let located = mms
        .locate(code)
        .expect("reads")
        .expect("a concept with the code");
    mms.advisories(located.concept, code).expect("reads")
}

/// The stems the required-axis warnings name.
fn warned(mms: &Icd11Provider, code: &str) -> Vec<String> {
    advisories(mms, code)
        .into_iter()
        .filter(|text| text.contains("'hasCausingCondition'") && text.contains("is required"))
        .filter_map(|text| {
            let (_, rest) = text.split_once("of '")?;
            let (stem, _) = rest.split_once('\'')?;
            Some(stem.to_owned())
        })
        .collect()
}

#[test]
fn a_code_on_its_own_with_a_required_axis_is_warned_about_as_written() {
    let (_dir, mms) = mms();
    assert_eq!(warned(&mms, OTHER_VIBRIO_CODE), [OTHER_VIBRIO_CODE]);
    assert_eq!(
        warned(&mms, OTHER_VIBRIO),
        [OTHER_VIBRIO],
        "the entity id as written"
    );
    assert_eq!(
        warned(&mms, CHOLERA_CODE),
        Vec::<String>::new(),
        "no required axis"
    );
}

#[test]
fn a_qualifier_or_a_member_on_the_required_axis_fills_it() {
    let (_dir, mms) = mms();
    assert_eq!(
        warned(&mms, &format!("{OTHER_VIBRIO_CODE}&{SEPSIS_CODE}")),
        Vec::<String>::new(),
        "its own qualifier"
    );
    assert_eq!(
        warned(&mms, &format!("{OTHER_VIBRIO_CODE}/{SEPSIS_CODE}")),
        Vec::<String>::new(),
        "a member of the root"
    );
}

#[test]
fn a_member_is_filled_by_its_own_qualifiers_alone_and_warned_about_once() {
    let (_dir, mms) = mms();
    assert_eq!(
        warned(&mms, &format!("{CHOLERA_CODE}/{OTHER_VIBRIO_CODE}")),
        [OTHER_VIBRIO_CODE]
    );
    assert_eq!(
        warned(
            &mms,
            &format!("{CHOLERA_CODE}/{OTHER_VIBRIO_CODE}/{SEPSIS_CODE}")
        ),
        [OTHER_VIBRIO_CODE],
        "a sibling member does not qualify the member"
    );
    assert_eq!(
        warned(
            &mms,
            &format!("{CHOLERA_CODE}/{OTHER_VIBRIO_CODE}/{OTHER_VIBRIO_CODE}")
        ),
        [OTHER_VIBRIO_CODE],
        "a duplicate member once"
    );
    assert_eq!(
        warned(
            &mms,
            &format!("{CHOLERA}/{OTHER_VIBRIO}/{OTHER_VIBRIO_CODE}")
        ),
        [OTHER_VIBRIO],
        "the same member in two spellings once, as first written"
    );
    assert_eq!(
        warned(
            &mms,
            &format!("{CHOLERA_CODE}/{OTHER_VIBRIO_CODE}&{SEPSIS_CODE}")
        ),
        Vec::<String>::new(),
        "the member's own qualifier fills its axis"
    );
}

#[test]
fn the_warning_leaves_the_code_valid() {
    let (_dir, mms) = mms();
    let mut registry = Registry::default();
    registry.register(Arc::new(mms)).expect("registers");
    let answer = validate_code(
        &registry,
        &Invocation::Type,
        &ValidateCodeInput {
            url: Some(MMS.to_owned()),
            code: Some(format!("{CHOLERA_CODE}/{OTHER_VIBRIO_CODE}")),
            ..ValidateCodeInput::default()
        },
    )
    .expect("validates");
    assert!(answer.result, "{answer:?}");
    let warnings: Vec<_> = answer
        .issues
        .iter()
        .filter(|issue| issue.severity == "warning")
        .map(|issue| (issue.code, issue.kind, issue.expression.as_deref()))
        .collect();
    assert_eq!(warnings, [("business-rule", "code-rule", Some("code"))]);
}
