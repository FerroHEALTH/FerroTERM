// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The LOINC provider over the testkit's release-shaped artifact
//! (<https://hl7.org/fhir/R4B/loinc.html>).

use ferroterm_testkit::loinc::{
    ANSWER_LIST, CHEM_CLASS, CHEMISTRY_PART, GLUCOSE, GLUCOSE_PART, NO, OLD_GLUCOSE, SODIUM,
    SURVEY, VERSION, YES, code, write_artifact,
};
use fhir_terminology::loinc::{LoincProvider, OpenError, SYSTEM};
use fhir_terminology::provider::filter::{Filter, FilterOperator};
use fhir_terminology::provider::{CodeSystemProvider, Concept, error::ProviderError};

fn provider() -> (tempfile::TempDir, LoincProvider) {
    let dir = tempfile::tempdir().expect("tempdir");
    write_artifact(dir.path()).expect("builds");
    let provider = LoincProvider::open(dir.path(), "en").expect("opens");
    (dir, provider)
}

fn filter(property: &str, op: FilterOperator, value: &str) -> Filter {
    Filter {
        property: property.to_owned(),
        op,
        value: value.to_owned(),
    }
}

fn codes(provider: &LoincProvider, set: impl IntoIterator<Item = u32>) -> Vec<String> {
    let mut out: Vec<String> = set
        .into_iter()
        .filter_map(|i| provider.code(Concept::new(i)).expect("reads"))
        .collect();
    out.sort();
    out
}

#[test]
fn codes_locate_without_case_and_display_the_long_common_name() {
    let (_dir, provider) = provider();
    assert_eq!(provider.identity().url, SYSTEM);
    assert_eq!(provider.identity().version, VERSION);
    assert_eq!(provider.declaration().languages, ["en", "nl-NL"]);
    let glucose = provider
        .locate(&code(GLUCOSE))
        .expect("reads")
        .expect("glucose");
    let part = provider
        .locate(&code(GLUCOSE_PART).to_ascii_lowercase())
        .expect("reads")
        .expect("part, lower case");
    assert_eq!(
        part.code,
        code(GLUCOSE_PART),
        "the stored spelling comes back"
    );
    assert_eq!(
        provider
            .display(glucose.concept, None)
            .expect("reads")
            .as_deref(),
        Some("Glucose [Mass/volume] in Blood")
    );
    assert_eq!(
        provider
            .display(glucose.concept, Some("nl-NL"))
            .expect("reads")
            .as_deref(),
        Some("Glucose [massa/volume] in bloed")
    );
    assert_eq!(
        provider
            .display(glucose.concept, Some("de"))
            .expect("reads")
            .as_deref(),
        Some("Glucose [Mass/volume] in Blood"),
        "English when the language is missing"
    );
    assert_eq!(
        provider
            .display(part.concept, None)
            .expect("reads")
            .as_deref(),
        Some("Glucose")
    );
    let designations = provider
        .designations(glucose.concept, Some("nl"))
        .expect("reads");
    assert_eq!(
        designations.len(),
        3,
        "the Dutch long common name, short name, and display name"
    );
    assert!(provider.locate("99999-9").expect("reads").is_none());
    let old = provider
        .locate(&code(OLD_GLUCOSE))
        .expect("reads")
        .expect("old");
    let status = provider.status(old.concept).expect("reads");
    assert!(!status.active);
    assert_eq!(status.inactive_reason.as_deref(), Some("DEPRECATED"));
    assert_eq!(status.noted_status, None, "an inactive code is not noted");
}

#[test]
fn a_status_other_than_active_or_deprecated_is_noted_and_stays_active() {
    // <https://terminology.hl7.org/7.5.0/en/LOINC.html>: only DEPRECATED is inactive.
    let (_dir, provider) = provider();
    let survey = provider
        .locate(&code(SURVEY))
        .expect("reads")
        .expect("survey");
    let status = provider.status(survey.concept).expect("reads");
    assert!(status.active);
    assert_eq!(status.inactive_reason, None);
    assert_eq!(status.noted_status.as_deref(), Some("TRIAL"));
    let glucose = provider
        .locate(&code(GLUCOSE))
        .expect("reads")
        .expect("glucose");
    let status = provider.status(glucose.concept).expect("reads");
    assert!(status.active);
    assert_eq!(status.noted_status, None, "ACTIVE is not noted");
}

#[test]
fn a_class_type_carries_what_its_value_means() {
    // <https://terminology.hl7.org/7.5.0/en/LOINC.html>: "1=Laboratory class; ...; 4=Surveys".
    let (_dir, provider) = provider();
    for (term, described) in [(GLUCOSE, "Laboratory class"), (SURVEY, "Surveys")] {
        let located = provider.locate(&code(term)).expect("reads").expect("term");
        let class_type = provider
            .properties(located.concept)
            .expect("reads")
            .into_iter()
            .find(|p| p.code == "CLASSTYPE")
            .expect("a CLASSTYPE");
        assert_eq!(class_type.description.as_deref(), Some(described));
    }
}

#[test]
fn properties_carry_every_field_and_the_hierarchy() {
    let (_dir, provider) = provider();
    let glucose = provider
        .locate(&code(GLUCOSE))
        .expect("reads")
        .expect("glucose");
    let props: Vec<String> = provider
        .properties(glucose.concept)
        .expect("reads")
        .into_iter()
        .map(|p| {
            format!(
                "{}={}",
                p.code,
                p.value.as_ref().expect("a value").as_text()
            )
        })
        .collect();
    assert!(props.contains(&String::from("CLASS=CHEM")));
    assert!(
        props.contains(&format!("COMPONENT={}", code(GLUCOSE_PART))),
        "the axis is the linked part (a Coding on the FHIR LOINC page): {props:?}"
    );
    assert!(
        props.contains(&String::from("PROPERTY=MCnc")),
        "an axis without a link keeps its text"
    );
    assert!(props.contains(&String::from("copyright=LOINC")));
    assert!(props.contains(&format!("parent={}", code(GLUCOSE_PART))));
    assert!(props.contains(&String::from("inactive=false")));
    let sodium = provider
        .locate(&code(SODIUM))
        .expect("reads")
        .expect("sodium");
    let sodium_props: Vec<String> = provider
        .properties(sodium.concept)
        .expect("reads")
        .into_iter()
        .map(|p| {
            format!(
                "{}={}",
                p.code,
                p.value.as_ref().expect("a value").as_text()
            )
        })
        .collect();
    assert!(sodium_props.contains(&String::from("copyright=3rdParty")));
    let survey = provider
        .locate(&code(SURVEY))
        .expect("reads")
        .expect("survey");
    let survey_props: Vec<String> = provider
        .properties(survey.concept)
        .expect("reads")
        .into_iter()
        .map(|p| {
            format!(
                "{}={}",
                p.code,
                p.value.as_ref().expect("a value").as_text()
            )
        })
        .collect();
    assert!(survey_props.contains(&format!("answer-list={}", code(ANSWER_LIST))));
    let hierarchy = provider.hierarchy().expect("a hierarchy");
    let chemistry = provider
        .locate(&code(CHEMISTRY_PART))
        .expect("reads")
        .expect("chemistry");
    assert!(
        hierarchy
            .ancestors(glucose.concept)
            .contains(chemistry.concept.index())
    );
}

#[test]
fn filters_follow_the_fhir_page() {
    let (_dir, provider) = provider();
    let chem = provider
        .filter(&filter("CLASS", FilterOperator::Equal, "CHEM"))
        .expect("filters");
    let mut expected = vec![code(GLUCOSE), code(OLD_GLUCOSE), code(SODIUM)];
    expected.sort();
    assert_eq!(codes(&provider, chem), expected);
    let regex = provider
        .filter(&filter("COMPONENT", FilterOperator::Regex, "^Gluc"))
        .expect("filters");
    assert_eq!(
        regex.len(),
        3,
        "the two glucose terms and the survey term, by their part names"
    );
    let third_party = provider
        .filter(&filter("copyright", FilterOperator::Equal, "3rdParty"))
        .expect("filters");
    assert_eq!(codes(&provider, third_party), [code(SODIUM)]);
    let parent = provider
        .filter(&filter(
            "parent",
            FilterOperator::Equal,
            &code(GLUCOSE_PART),
        ))
        .expect("filters");
    assert_eq!(
        parent.len(),
        2,
        "the two glucose terms sit directly under the part"
    );
    let ancestor = provider
        .filter(&filter(
            "ancestor",
            FilterOperator::Equal,
            &code(CHEMISTRY_PART),
        ))
        .expect("filters");
    assert_eq!(
        ancestor.len(),
        5,
        "the glucose part, the sodium class part, and the three terms under chemistry"
    );
    assert!(matches!(
        provider.filter(&filter("ancestor", FilterOperator::Equal, "LP99999-9")),
        Err(ProviderError::UnknownCode(_))
    ));
    assert_eq!(
        provider.all().expect("all").len(),
        13,
        "4 terms, 5 parts, the class part only the hierarchy names, 1 list, 2 answers"
    );
    let hits = provider
        .text_match("bloed", Some("nl"))
        .expect("searches")
        .concepts;
    assert_eq!(hits.len(), 1);
    assert!(
        provider
            .text_match("bloed", None)
            .expect("searches")
            .concepts
            .is_empty(),
        "with no language asked for, the display language is searched"
    );
}

#[test]
fn implicit_value_sets_cover_all_answer_lists_and_parts() {
    let (_dir, provider) = provider();
    let all = provider
        .implicit_value_set("http://loinc.org/vs")
        .expect("implicit")
        .expect("compose");
    assert!(all.include[0].filters.is_empty() && all.include[0].concepts.is_empty());
    let list = provider
        .implicit_value_set(&format!("http://loinc.org/vs/{}", code(ANSWER_LIST)))
        .expect("implicit")
        .expect("compose");
    let answers: Vec<&str> = list.include[0]
        .concepts
        .iter()
        .map(|c| c.code.as_str())
        .collect();
    assert_eq!(answers, [code(YES), code(NO)]);
    let part = provider
        .implicit_value_set(&format!(
            "http://loinc.org/vs/{}",
            code(GLUCOSE_PART).to_ascii_lowercase()
        ))
        .expect("implicit")
        .expect("compose");
    assert_eq!(part.include[0].filters[0].property, "ancestor");
    assert!(
        provider
            .implicit_value_set("http://loinc.org/vs/LL99999-9")
            .expect("implicit")
            .is_err()
    );
    assert!(
        provider
            .implicit_value_set(&format!("http://loinc.org/vs/{}", code(GLUCOSE)))
            .expect("implicit")
            .is_err(),
        "a term is neither a list nor a part"
    );
    assert!(
        provider
            .implicit_value_set("http://loinc.org/other")
            .is_none()
    );
    let dir = tempfile::tempdir().expect("tempdir");
    ferroterm_testkit::snomed::write(dir.path()).expect("writes");
    assert!(matches!(
        LoincProvider::open(dir.path(), "en"),
        Err(OpenError::NotLoinc(_))
    ));
}

#[test]
fn axis_filters_reach_the_linked_parts_and_class_parts_carry_their_terms() {
    let (_dir, provider) = provider();
    let filter = |property: &str, op: FilterOperator, value: &str| Filter {
        property: property.to_owned(),
        op,
        value: value.to_owned(),
    };
    let mut glucoses = vec![code(GLUCOSE), code(OLD_GLUCOSE)];
    glucoses.sort();
    let by_code = provider
        .filter(&filter(
            "COMPONENT",
            FilterOperator::Equal,
            &code(GLUCOSE_PART),
        ))
        .expect("filters");
    assert_eq!(codes(&provider, by_code), glucoses, "the part code");
    let by_name = provider
        .filter(&filter("COMPONENT", FilterOperator::Equal, "Glucose"))
        .expect("filters");
    assert_eq!(
        codes(&provider, by_name),
        glucoses,
        "the part name, never another part's display name"
    );
    let by_text = provider
        .filter(&filter("COMPONENT", FilterOperator::Equal, "Sodium"))
        .expect("filters");
    assert_eq!(
        codes(&provider, by_text),
        [code(SODIUM)],
        "an unlinked term keeps its column text"
    );
    let regex = provider
        .filter(&filter("COMPONENT", FilterOperator::Regex, "^S"))
        .expect("filters");
    assert_eq!(codes(&provider, regex), [code(SODIUM)]);
    let class = provider
        .locate(&code(ferroterm_testkit::loinc::SODIUM_CLASS))
        .expect("reads")
        .expect("the class part only the hierarchy names");
    assert_eq!(
        provider
            .display(class.concept, None)
            .expect("reads")
            .as_deref(),
        Some("Sodium | Serum or Plasma | Chemistry")
    );
    let under_class = provider
        .filter(&filter(
            "concept",
            FilterOperator::IsA,
            &code(ferroterm_testkit::loinc::SODIUM_CLASS),
        ))
        .expect("filters");
    let mut expected = vec![code(ferroterm_testkit::loinc::SODIUM_CLASS), code(SODIUM)];
    expected.sort();
    assert_eq!(
        codes(&provider, under_class),
        expected,
        "the term hangs under the class part"
    );
}

/// The FHIR LOINC page's templates for the implicit value sets
/// (<https://hl7.org/fhir/R4B/loinc.html>, "Implicit Value Sets").
#[test]
fn implicit_value_sets_carry_the_template_fields() {
    let (_dir, provider) = provider();
    let list = provider.implicit_metadata(&format!("http://loinc.org/vs/{}", code(ANSWER_LIST)));
    assert_eq!(list.version.as_deref(), Some(VERSION));
    assert_eq!(list.name.as_deref(), Some("Yes or no"));
    assert_eq!(
        list.description.as_deref(),
        Some("LOINC Answer List for Yes or no")
    );
    let part = provider.implicit_metadata(&format!(
        "http://loinc.org/vs/{}",
        code(GLUCOSE_PART).to_ascii_lowercase()
    ));
    assert_eq!(part.version.as_deref(), Some(VERSION));
    assert_eq!(
        part.name,
        Some(format!(
            "LOINC Value Set from Multi-Axial Hierarchy code {}",
            code(GLUCOSE_PART)
        ))
    );
    assert_eq!(
        part.description.as_deref(),
        Some("All LOINC codes for Glucose")
    );
    let all = provider.implicit_metadata("http://loinc.org/vs");
    assert_eq!(all.version.as_deref(), Some(VERSION));
    assert_eq!(all.name, None, "the page prints no template for every code");
}

/// The tx ecosystem IG, LOINC: "Servers SHALL also accept the Part code for
/// the class as the value of a `CLASS` filter"
/// (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>).
#[test]
fn a_class_filter_takes_the_class_part_code() {
    let (_dir, provider) = provider();
    let mut chemistry = vec![code(GLUCOSE), code(OLD_GLUCOSE), code(SODIUM)];
    chemistry.sort();
    let by_part = provider
        .filter(&filter("CLASS", FilterOperator::Equal, &code(CHEM_CLASS)))
        .expect("filters");
    assert_eq!(codes(&provider, by_part), chemistry);
    let listed = provider
        .filter(&filter(
            "CLASS",
            FilterOperator::In,
            &format!("{},PANEL.CHEM", code(CHEM_CLASS).to_ascii_lowercase()),
        ))
        .expect("filters");
    chemistry.push(code(SURVEY));
    chemistry.sort();
    assert_eq!(
        codes(&provider, listed),
        chemistry,
        "a part code and a name"
    );
    let not_a_class = provider
        .filter(&filter("CLASS", FilterOperator::Equal, &code(GLUCOSE_PART)))
        .expect("filters");
    assert!(not_a_class.is_empty(), "a component part names no class");
    let class = provider
        .locate(&code(CHEM_CLASS))
        .expect("reads")
        .expect("the class part");
    assert!(
        provider
            .properties(class.concept)
            .expect("reads")
            .iter()
            .all(|p| p.code != "part-type"),
        "the part type is the provider's own, never a listed property"
    );
    assert!(
        provider
            .declaration()
            .filters
            .iter()
            .all(|f| f.code != "part-type")
    );
}

/// The configured default language is the display language, and the language
/// a text search that names none is in, when the release carries it.
#[test]
fn the_configured_default_language_leads_where_the_release_carries_it() {
    let dir = tempfile::tempdir().expect("tempdir");
    write_artifact(dir.path()).expect("builds");
    let dutch = LoincProvider::open(dir.path(), "nl-NL").expect("opens");
    assert_eq!(dutch.language(), Some("nl-NL"));
    let glucose = dutch
        .locate(&code(GLUCOSE))
        .expect("reads")
        .expect("glucose");
    assert_eq!(
        dutch
            .display(glucose.concept, None)
            .expect("reads")
            .as_deref(),
        Some("Glucose [massa/volume] in bloed")
    );
    assert_eq!(
        dutch
            .text_match("bloed", None)
            .expect("searches")
            .concepts
            .len(),
        1
    );
    let german = LoincProvider::open(dir.path(), "de").expect("opens");
    assert_eq!(
        german.language(),
        Some("en"),
        "the release carries no German"
    );
}

/// A property the loaded release does not carry is not declared.
///
/// The FHIR LOINC page's property table still lists `DOCUMENT_SECTION`
/// (<https://hl7.org/fhir/R4B/loinc.html>), a column `Loinc.csv` no longer
/// has, so declaring it would advertise a property no concept can carry and a
/// filter that can only answer nothing (#278).
#[test]
fn the_declaration_names_only_the_properties_the_release_carries() {
    let (_dir, provider) = provider();
    let declared: Vec<&str> = provider
        .declaration()
        .properties
        .iter()
        .map(|p| p.code.as_str())
        .collect();
    assert!(
        declared.contains(&"COMPONENT"),
        "a column the release has: {declared:?}"
    );
    assert!(
        !declared.contains(&"DOCUMENT_SECTION"),
        "a column the release does not have: {declared:?}"
    );
}

/// The answer-list and Document Ontology filters tx.fhir.org answers.
///
/// No specification defines them: the FHIR LOINC page names three filter
/// families and has carried a `TODO: Document Ontology` placeholder since STU3
/// (<https://hl7.org/fhir/R4B/loinc.html>), so these are compatibility with one
/// server and the mapping from its kebab-case names to the release's
/// `PartTypeName`s is ours (#277).
#[test]
fn the_answer_list_and_document_filters_answer_what_tx_fhir_org_answers() {
    let (_dir, provider) = provider();
    let codes = |filter: Filter| -> Vec<String> {
        provider
            .filter(&filter)
            .expect("filters")
            .iter()
            .map(|index| {
                provider
                    .code(Concept::new(index))
                    .expect("reads")
                    .unwrap_or_default()
            })
            .collect()
    };
    let by = |property: &str, op: FilterOperator, value: &str| Filter {
        property: property.to_owned(),
        op,
        value: value.to_owned(),
    };
    let answers = codes(by("LIST", FilterOperator::Equal, &code(ANSWER_LIST)));
    assert!(!answers.is_empty(), "the answers of the list: {answers:?}");
    assert_eq!(
        codes(by("answers-for", FilterOperator::Equal, &code(ANSWER_LIST))),
        answers,
        "the other name answers the same"
    );
    assert_eq!(
        codes(by("answers-for", FilterOperator::Equal, &code(SURVEY))),
        answers,
        "a term answers with the answers of the list it links to"
    );
    assert!(
        codes(by("LIST", FilterOperator::Equal, "no-such-list")).is_empty(),
        "a value that names neither a list nor a term selects nothing"
    );
    assert!(
        provider
            .filter(&by("LIST", FilterOperator::Regex, ".*"))
            .is_err(),
        "the filter answers `=` alone"
    );
}

// NOTE: "For comparison purposes, LOINC codes, displays, and property values are not case
// sensitive" (<https://terminology.hl7.org/7.0.1/LOINC.html>, Case Sensitivity).
#[test]
fn a_property_value_is_compared_without_case() {
    let (_dir, provider) = provider();
    let count = |op: FilterOperator, value: &str| {
        provider
            .filter(&Filter {
                property: String::from("ORDER_OBS"),
                op,
                value: value.to_owned(),
            })
            .expect("filters")
            .len()
    };
    let exact = count(FilterOperator::In, "Order,Both");
    assert!(exact > 0, "the fixture has such terms");
    assert_eq!(count(FilterOperator::In, "order,BOTH"), exact);
    assert_eq!(
        count(FilterOperator::Equal, "both"),
        count(FilterOperator::Equal, "Both")
    );
    assert_eq!(
        count(FilterOperator::NotIn, "ORDER,both"),
        count(FilterOperator::NotIn, "Order,Both")
    );
}

// NOTE: test cases 1.12.0 take `CLASSTYPE in Claims attachment,Surveys` as the names of the
// numbers (the IG's changelog, LOINC property `in` filters); the names are UTG's.
#[test]
fn a_class_type_filter_takes_the_names_of_the_numbers() {
    let (_dir, provider) = provider();
    let count = |op: FilterOperator, value: &str| {
        provider
            .filter(&Filter {
                property: String::from("CLASSTYPE"),
                op,
                value: value.to_owned(),
            })
            .expect("filters")
            .len()
    };
    let by_number = count(FilterOperator::In, "1,4");
    assert!(by_number > 0, "the fixture has such terms");
    assert_eq!(
        count(FilterOperator::In, "Laboratory class,surveys"),
        by_number
    );
    assert_eq!(
        count(FilterOperator::Equal, "Laboratory class"),
        count(FilterOperator::Equal, "1")
    );
}

// NOTE: "the filter `answer-list` = code: all the answer lists (LL) that the answer (LA) is in"
// (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>, LOINC).
#[test]
fn answer_list_selects_the_lists_an_answer_is_in() {
    let (_dir, provider) = provider();
    let lists = |value: &str| -> Vec<String> {
        provider
            .filter(&Filter {
                property: String::from("answer-list"),
                op: FilterOperator::Equal,
                value: value.to_owned(),
            })
            .expect("filters")
            .iter()
            .map(|index| {
                provider
                    .code(Concept::new(index))
                    .expect("reads")
                    .unwrap_or_default()
            })
            .collect()
    };
    assert_eq!(lists(&code(YES)), [code(ANSWER_LIST)]);
    assert_eq!(lists(&code(NO)), [code(ANSWER_LIST)]);
    assert_eq!(
        lists(&code(ANSWER_LIST)),
        Vec::<String>::new(),
        "a list is in no list"
    );
    assert_eq!(lists("no-such-answer"), Vec::<String>::new());
}
// NOTE: `displayLanguage` "Specifies the language to be used for description
// when validating the display property"
// (<https://hl7.org/fhir/R4B/codesystem-operation-validate-code.html>).
#[test]
fn a_display_in_the_releases_language_does_not_satisfy_a_request_for_another_one() {
    use std::sync::Arc;

    use fhir_terminology::operations::Invocation;
    use fhir_terminology::operations::validate_code::{ValidateCodeInput, validate_code};
    use fhir_terminology::registry::Registry;

    let (_dir, p) = provider();
    assert_eq!(p.language(), Some("en"));
    let mut registry = Registry::default();
    registry.register(Arc::new(p)).expect("registers");
    let ask = |term: &str, display: &str| {
        validate_code(
            &registry,
            &Invocation::Type,
            &ValidateCodeInput {
                url: Some(SYSTEM.to_owned()),
                code: Some(code(term)),
                display: Some(display.to_owned()),
                display_language: Some(String::from("nl")),
                ..ValidateCodeInput::default()
            },
        )
        .expect("validates")
    };

    // Glucose carries a Dutch linguistic variant, so the English long common
    // name is not a display in Dutch and the Dutch one is named.
    let wrong = ask(GLUCOSE, "Glucose [Mass/volume] in Blood");
    assert!(!wrong.result, "{wrong:?}");
    assert_eq!(
        wrong.display.as_deref(),
        Some("Glucose [massa/volume] in bloed")
    );
    let issue = wrong.issues.first().expect("an issue");
    assert_eq!(issue.severity, "error");
    assert_eq!(issue.kind, "invalid-display");
    assert_eq!(
        issue.message_id(),
        Some("Display_Name_for__should_be_one_of__instead_of")
    );
    assert!(
        issue.text.contains("Glucose [massa/volume] in bloed"),
        "{}",
        issue.text
    );
    assert_eq!(wrong.message.as_deref(), Some(issue.text.as_str()));

    // Sodium has no variant at all: the English display stands, and the answer
    // says the requested language has none.
    let none = ask(SODIUM, "Sodium [Moles/volume] in Serum or Plasma");
    assert!(none.result, "{none:?}");
    let issue = none.issues.first().expect("an issue");
    assert_eq!(issue.severity, "information");
    assert_eq!(issue.kind, "invalid-display");
    assert_eq!(
        issue.message_id(),
        Some("NO_VALID_DISPLAY_FOUND_NONE_FOR_LANG_OK")
    );
    assert!(none.message.is_some(), "{none:?}");
}

#[test]
fn every_declared_implicit_value_set_form_resolves() {
    // The `/vs`, `/vs/[id]`, and `/vs/[partcode]` forms of
    // <https://hl7.org/fhir/R4B/loinc.html>, "Implicit Value Sets".
    let (_dir, provider) = provider();
    crate::implicit_forms::every_form_resolves(
        &provider,
        &[
            ("http://loinc.org/vs", &[]),
            ("http://loinc.org/vs/[id]", &[&code(ANSWER_LIST)]),
            ("http://loinc.org/vs/[partcode]", &[&code(GLUCOSE_PART)]),
        ],
    );
}
