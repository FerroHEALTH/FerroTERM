// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! `--lab-tests`: a laboratory's list of test names in each form it comes in.

#![expect(
    clippy::disallowed_types,
    reason = "the tests' fixtures and assertions are JSON"
)]

use std::path::{Path, PathBuf};

use ferroterm_build::lab::options::Lab;
use ferroterm_build::lab::{Error, LOINC, Report, build, child};
use ferroterm_testkit::lab::{
    FIRST, MAP, OTHER, ROWS, SECOND, SYSTEM, load, options, table, write_delimited,
};
use ferroterm_testkit::tables::write_xlsx;
use serde_json::{Value, json};

/// The JSON of `name` in the directory of `report`.
fn read(report: &Report, name: &str) -> Value {
    let text = std::fs::read_to_string(report.dir.join(name)).expect("reads");
    serde_json::from_str(&text).expect("JSON")
}

/// The map of `report`.
fn map(report: &Report) -> Value {
    read(report, "ConceptMap-lab-analyser-1.json")
}

/// The LOINC codes the map of `report` gives `code`.
fn loinc(report: &Report, code: &str) -> Vec<String> {
    map(report)
        .pointer("/group/0/element")
        .and_then(Value::as_array)
        .expect("elements")
        .iter()
        .find(|element| element["code"] == code)
        .and_then(|element| element["target"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|target| target["code"].as_str().map(str::to_owned))
        .collect()
}

/// Loads `lab` into a directory of `dir`.
fn run(dir: &Path, lab: &Lab) -> Result<Report, Error> {
    build(lab, &dir.join("out")).map(|report| report.expect("a list is named"))
}

/// The problems of a refusal.
fn problems(refused: Error) -> String {
    match refused {
        Error::Refused { problems, .. } => problems.join("\n"),
        other => panic!("refused by its content: {other}"),
    }
}

/// Writes `text` as `name` in `dir`.
fn file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("writes");
    path
}

#[test]
fn a_table_becomes_a_map_and_names_what_the_laboratory_has_to_decide() {
    let dir = tempfile::tempdir().expect("tempdir");
    let report = load(dir.path(), dir.path(), "2099-01", &ROWS).expect("loads");
    assert_eq!(report.dir, dir.path().join("lab-analyser-1"));
    assert!(!report.replaced);
    let map = map(&report);
    assert_eq!(map["url"], MAP);
    assert_eq!(map["version"], "2099-01");
    assert_eq!(map["publisher"], "Invented Maker");
    assert_eq!(map["group"][0]["source"], SYSTEM);
    assert_eq!(map["group"][0]["target"], LOINC);
    assert_eq!(loinc(&report, "1069"), [FIRST, SECOND], "both are kept");
    assert_eq!(loinc(&report, "1070"), [OTHER]);
    assert_eq!(
        map["group"][0]["element"][2]["target"][0]["equivalence"], "unmatched",
        "a test without a LOINC code says so"
    );
    let undecided: Vec<(&str, Vec<&str>)> = report
        .undecided()
        .map(|(code, test)| {
            let places = test.loinc.iter().flat_map(|given| &given.places);
            (code, places.map(String::as_str).collect())
        })
        .collect();
    assert_eq!(
        undecided,
        [("1069", vec!["row 2: Serum, mmol/L", "row 3: Serum, mg/dL"])],
        "each code is named with the row that gives it"
    );
}

#[test]
fn a_workbook_and_an_export_of_it_say_the_same() {
    let dir = tempfile::tempdir().expect("tempdir");
    let rows = table("2099-01", &ROWS);
    let borrowed: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
    let workbook = dir.path().join("list.xlsx");
    write_xlsx(&workbook, "LOINC Mapping", &borrowed).expect("writes");
    let export = dir.path().join("list.csv");
    write_delimited(&export, &rows, ";").expect("writes");
    let tests = [workbook, export].map(|file| {
        build(&options(file.clone()), &dir.path().join("out"))
            .unwrap_or_else(|error| panic!("{}: {error}", file.display()))
            .expect("a list")
            .tests
    });
    assert_eq!(tests[0], tests[1]);
    assert_eq!(tests[0].len(), 3);

    let elsewhere = dir.path().join("elsewhere.xlsx");
    write_xlsx(&elsewhere, "LIVD Publication", &borrowed).expect("writes");
    let refused = run(dir.path(), &options(elsewhere)).expect_err("refused");
    assert!(
        refused.to_string().contains("no worksheet `LOINC mapping`"),
        "{refused}"
    );
}

#[test]
fn the_record_of_a_load_names_the_file_its_digest_and_the_time() {
    let dir = tempfile::tempdir().expect("tempdir");
    let report = load(dir.path(), dir.path(), "2099-01", &ROWS).expect("loads");
    let record = read(&report, "Provenance-lab-analyser-1.json");
    assert_eq!(
        record["target"][0]["reference"],
        format!("{MAP}|2099-01"),
        "{record}"
    );
    let source = &record["entity"][0];
    assert_eq!(source["role"], "source");
    assert_eq!(source["what"]["display"], "list-2099-01.csv");
    assert_eq!(source["what"]["identifier"]["value"], report.sha256);
    assert!(
        record["recorded"]
            .as_str()
            .is_some_and(|recorded| recorded.ends_with('Z')),
        "{record}"
    );
}

#[test]
fn a_wrong_file_is_refused_whole_and_the_earlier_list_stands() {
    let dir = tempfile::tempdir().expect("tempdir");
    let earlier = load(dir.path(), dir.path(), "2099-01", &ROWS).expect("loads");
    let mut rows = ROWS;
    rows[1][4] = "9999902-4";
    rows[2][1] = "";
    let said = problems(load(dir.path(), dir.path(), "2099-02", &rows).expect_err("refused"));
    assert!(
        said.contains("row 3: `9999902-4` is no LOINC code"),
        "{said}"
    );
    assert!(said.contains("row 4: a test needs"), "{said}");
    assert_eq!(map(&earlier)["version"], "2099-01", "nothing was written");

    let mut unnamed = table("2099-02", &ROWS);
    unnamed[0][3] = "Test number";
    let path = dir.path().join("unnamed.csv");
    write_delimited(&path, &unnamed, ",").expect("writes");
    let refused = run(dir.path(), &options(path)).expect_err("refused");
    assert!(
        refused.to_string().contains("Vendor Analyte Code"),
        "the missing column is named: {refused}"
    );

    let mut twice = table("2099-02", &ROWS);
    twice[0][6] = "LOINC term";
    let path = dir.path().join("twice.csv");
    write_delimited(&path, &twice, ",").expect("writes");
    let said = problems(run(dir.path(), &options(path)).expect_err("refused"));
    assert!(said.contains("`LOINC term` stands in it twice"), "{said}");
}

#[test]
fn a_new_list_takes_the_place_of_the_old_one_and_of_nothing_else() {
    let dir = tempfile::tempdir().expect("tempdir");
    load(dir.path(), dir.path(), "2099-01", &ROWS).expect("loads");
    let report = load(dir.path(), dir.path(), "2099-02", &ROWS[2..]).expect("loads");
    assert!(report.replaced);
    assert_eq!(map(&report)["version"], "2099-02");
    assert_eq!(loinc(&report, "1069"), [""; 0], "the old rows are gone");
    let left: Vec<String> = std::fs::read_dir(dir.path())
        .expect("lists")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.contains("lab-"))
        .collect();
    assert_eq!(left, ["lab-analyser-1"], "no half of a load is left");

    let taken = dir.path().join("out");
    std::fs::create_dir_all(&taken).expect("creates");
    file(&taken, "manifest.json", "{}");
    let list = dir.path().join("list-2099-02.csv");
    let refused = run(dir.path(), &options(list)).expect_err("refused");
    assert!(matches!(refused, Error::Occupied(_)), "{refused}");
    assert!(taken.join("manifest.json").is_file(), "it is left as it is");
}

#[test]
fn a_list_of_two_models_is_loaded_for_one_of_them() {
    let dir = tempfile::tempdir().expect("tempdir");
    let rows = [
        ["Model A", "1", "Invented one", "mmol/L", FIRST],
        ["Model B", "1", "Invented two", "g/L", OTHER],
    ];
    let refused = load(dir.path(), dir.path(), "2099-01", &rows).expect_err("refused");
    let Error::Models(models) = refused else {
        panic!("the models are named: {refused}");
    };
    assert_eq!(
        models,
        ["Invented Maker, Model A", "Invented Maker, Model B"]
    );
    let lab = Lab {
        model: Some(String::from("Invented Maker, Model B")),
        ..options(dir.path().join("list-2099-01.csv"))
    };
    let report = run(dir.path(), &lab).expect("loads");
    assert_eq!(loinc(&report, "1"), [OTHER]);
}

#[test]
fn a_choice_leaves_the_one_code_and_has_to_be_one_the_list_gives() {
    let dir = tempfile::tempdir().expect("tempdir");
    load(dir.path(), dir.path(), "2099-01", &ROWS).expect("loads");
    let with = |choice: &str| Lab {
        choose: vec![choice.to_owned()],
        ..options(dir.path().join("list-2099-01.csv"))
    };
    let report = run(dir.path(), &with(&format!("1069={SECOND}"))).expect("loads");
    assert_eq!(loinc(&report, "1069"), [SECOND]);
    assert_eq!(report.undecided().count(), 0);
    for (choice, says) in [
        (format!("1069={OTHER}"), "does not give 1069"),
        (format!("999={FIRST}"), "has no test 999"),
        (String::from("1069"), "is not `CODE=LOINC`"),
    ] {
        let said = problems(run(dir.path(), &with(&choice)).expect_err("refused"));
        assert!(said.contains(says), "{choice}: {said}");
    }
}

#[test]
fn a_list_without_a_version_asks_for_one() {
    let dir = tempfile::tempdir().expect("tempdir");
    let refused = load(dir.path(), dir.path(), "", &ROWS).expect_err("refused");
    assert!(matches!(refused, Error::NoVersion), "{refused}");
    let lab = Lab {
        version: Some(String::from("mine")),
        ..options(dir.path().join("list-.csv"))
    };
    assert_eq!(run(dir.path(), &lab).expect("loads").version, "mine");
}

/// A LIVD Bundle whose map names `mapped`, over one test the instrument sends
/// as `1069`.
fn livd(mapped: &str) -> Value {
    let target = |loinc: &str, unit: &str| {
        json!({"code": mapped, "display": "Invented one", "target": [
            {"code": loinc, "display": "Invented term", "equivalence": "equivalent",
             "dependsOn": [{"property": "result", "value": unit}]}]})
    };
    json!({"resourceType": "Bundle", "type": "collection", "entry": [
        {"resource": {"resourceType": "Composition", "id": "c",
            "identifier": {"system": "http://example.org/livd", "value": "list 7"},
            "author": [{"display": "Invented Maker"}]}},
        {"resource": {"resourceType": "DeviceDefinition", "id": "d",
            "manufacturerString": "Invented Maker", "modelNumber": "Model A"}},
        {"resource": {"resourceType": "ObservationDefinition", "id": "internal-1",
            "extension": [{"url": "http://hl7.org/fhir/uv/livd/StructureDefinition/ext-device",
                "valueReference": {"reference": "DeviceDefinition/d"}}],
            "code": {"coding": [{"system": "http://example.org/maker", "code": "1069",
                "display": "Invented one"}]}}},
        {"resource": {"resourceType": "ConceptMap", "id": "m", "status": "active",
            "group": [{"target": LOINC,
                "element": [target(FIRST, "mmol/L"), target(SECOND, "mg/dL")]}]}}
    ]})
}

#[test]
fn a_livd_bundle_is_joined_to_the_code_the_instrument_sends() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = file(dir.path(), "livd.json", &livd("internal-1").to_string());
    let lab = Lab {
        model: Some(String::from("Invented Maker, Model A")),
        ..options(path)
    };
    let report = run(dir.path(), &lab).expect("loads");
    assert_eq!(report.version, "list 7");
    assert_eq!(loinc(&report, "1069"), [FIRST, SECOND]);
    let map = map(&report);
    assert_eq!(map["group"][0]["element"].as_array().map(Vec::len), Some(1));
    assert!(
        map["group"][0]["element"][0]["target"][0]
            .get("dependsOn")
            .is_none(),
        "LIVD's unit is text for a person, no condition for software"
    );
    assert_eq!(report.undecided().count(), 1);

    let path = file(dir.path(), "livd.json", &livd("elsewhere").to_string());
    let said = problems(run(dir.path(), &options(path)).expect_err("refused"));
    assert!(
        said.contains("ObservationDefinition/elsewhere: the map names it"),
        "{said}"
    );
}

/// The laboratory's own map, with `url` and one test of `loinc`.
fn own(url: &str, loinc: &str) -> String {
    json!({"resourceType": "ConceptMap", "id": "own", "url": url, "version": "3",
        "status": "active", "group": [{"source": SYSTEM, "target": LOINC, "element": [
            {"code": "7", "target": [{"code": loinc, "equivalence": "equivalent"}]}]}]})
    .to_string()
}

#[test]
fn a_concept_map_of_the_laboratory_is_kept_as_it_is_written() {
    let dir = tempfile::tempdir().expect("tempdir");
    let written = own(MAP, OTHER);
    let path = file(dir.path(), "own.json", &written);
    let report = run(dir.path(), &options(path)).expect("loads");
    assert_eq!(report.version, "3");
    assert_eq!(
        std::fs::read_to_string(report.dir.join("ConceptMap-lab-analyser-1.json")).expect("reads"),
        written
    );
    for (text, says) in [
        (own("http://example.org/other", OTHER), "`--lab-map` names"),
        (own(MAP, "9999903-1"), "is no LOINC code"),
        (
            String::from(r#"{"resourceType": "Patient"}"#),
            "it is a Patient",
        ),
    ] {
        let path = file(dir.path(), "own.json", &text);
        let said = problems(run(dir.path(), &options(path)).expect_err("refused"));
        assert!(said.contains(says), "{said}");
    }
}

#[test]
fn an_address_that_is_no_uri_is_refused_and_a_map_names_its_directory() {
    let dir = tempfile::tempdir().expect("tempdir");
    let lab = Lab {
        system: Some(String::from("analyser 1")),
        ..options(dir.path().join("none.csv"))
    };
    let refused = run(dir.path(), &lab).expect_err("refused");
    assert!(matches!(refused, Error::Address { .. }), "{refused}");
    assert_eq!(child("urn:oid:2.999.1"), "lab-2-999-1");
    assert_eq!(child("https://lab.example.org/ConceptMap/a_b/"), "lab-a-b");
}
