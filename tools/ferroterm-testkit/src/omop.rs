// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! A synthetic OMOP vocabulary export: the tab-delimited tables with a header
//! row that an Athena download holds, with invented concepts.
//!
//! The concept identifiers, names and codes are not OMOP's; the shape (the
//! columns of the OMOP CDM v5.4 vocabulary tables, the `None` vocabulary
//! naming the release, standard and non-standard concepts, a deleted one, a
//! synonym, typed relationships) is the export's
//! (<https://ohdsi.github.io/CommonDataModel/cdm54.html>).

use std::path::Path;

use ferroterm_build::omop::systems::Systems;

/// The release the `None` vocabulary row names, as `YYYYMMDD`.
pub const VERSION: &str = "20990131";
/// The `vocabulary_version` of the `None` row that names [`VERSION`].
pub const RELEASE: &str = "v5.0 31-JAN-99";
/// A standard measurement concept of the `LOINC` vocabulary, with a synonym.
pub const MEASUREMENT: &str = "9000001";
/// A standard drug ingredient.
pub const INGREDIENT: &str = "9000002";
/// A standard branded drug that `Is a` [`INGREDIENT`].
pub const BRANDED: &str = "9000003";
/// A non-standard concept that `Maps to` [`MEASUREMENT`].
pub const SOURCE: &str = "9000004";
/// A deleted concept (`invalid_reason` `D`).
pub const DELETED: &str = "9000005";
/// A concept of the `RESTRICTED` vocabulary, which a build can leave out.
pub const RESTRICTED: &str = "9000006";
/// The language concept the synonyms name.
pub const ENGLISH: &str = "9000100";
/// The language concept of a synonym in a language the build cannot place.
pub const UNPLACED: &str = "9000101";

/// The `CONCEPT` rows: id, name, domain, vocabulary, class, standard, code,
/// start, end, reason.
const CONCEPTS: [[&str; 10]; 8] = [
    [
        MEASUREMENT,
        "Example serum level",
        "Measurement",
        "LOINC",
        "Lab Test",
        "S",
        "X0001-1",
        "20000101",
        "20991231",
        "",
    ],
    [
        INGREDIENT,
        "examplomycin",
        "Drug",
        "EXAMPLE",
        "Ingredient",
        "S",
        "EX-1",
        "20000101",
        "20991231",
        "",
    ],
    [
        BRANDED,
        "Examplomycin Tablet [Brandex]",
        "Drug",
        "EXAMPLE",
        "Branded Drug Form",
        "S",
        "EX-2",
        "20000101",
        "20991231",
        "",
    ],
    [
        SOURCE,
        "Example level, local code",
        "Measurement",
        "EXAMPLE",
        "Lab Test",
        "",
        "EX-3",
        "20000101",
        "20991231",
        "",
    ],
    [
        DELETED,
        "Example retired level",
        "Measurement",
        "LOINC",
        "Lab Test",
        "",
        "X0002-2",
        "20000101",
        "20100630",
        "D",
    ],
    [
        RESTRICTED,
        "Example restricted procedure",
        "Procedure",
        "RESTRICTED",
        "Procedure",
        "S",
        "R-1",
        "20000101",
        "20991231",
        "",
    ],
    [
        ENGLISH,
        "English language",
        "Language",
        "EXAMPLE",
        "Language",
        "",
        "EN",
        "20000101",
        "20991231",
        "",
    ],
    [
        UNPLACED,
        "Example language",
        "Language",
        "EXAMPLE",
        "Language",
        "",
        "XX",
        "20000101",
        "20991231",
        "",
    ],
];

/// `CONCEPT.csv`.
#[must_use]
pub fn concept() -> String {
    let mut out = String::from(
        "concept_id\tconcept_name\tdomain_id\tvocabulary_id\tconcept_class_id\tstandard_concept\tconcept_code\tvalid_start_date\tvalid_end_date\tinvalid_reason\n",
    );
    for row in CONCEPTS {
        out.push_str(&row.join("\t"));
        out.push('\n');
    }
    out
}

/// `CONCEPT_SYNONYM.csv`: one synonym in English, one in a language the build
/// cannot place, and one that repeats the concept's name.
#[must_use]
pub fn concept_synonym() -> String {
    format!(
        "concept_id\tconcept_synonym_name\tlanguage_concept_id\n{MEASUREMENT}\tExample level in serum\t{ENGLISH}\n{MEASUREMENT}\tExemplum\t{UNPLACED}\n{MEASUREMENT}\tExample serum level\t{ENGLISH}\n"
    )
}

/// `CONCEPT_RELATIONSHIP.csv`: `Is a`, `Maps to` with its reverse, and a
/// deleted row the build skips.
#[must_use]
pub fn concept_relationship() -> String {
    let header = "concept_id_1\tconcept_id_2\trelationship_id\tvalid_start_date\tvalid_end_date\tinvalid_reason\n";
    let rows = [
        (BRANDED, INGREDIENT, "Is a", ""),
        (INGREDIENT, BRANDED, "Subsumes", ""),
        (SOURCE, MEASUREMENT, "Maps to", ""),
        (MEASUREMENT, SOURCE, "Mapped from", ""),
        (DELETED, MEASUREMENT, "Maps to", "D"),
    ];
    let mut out = String::from(header);
    for (one, two, relationship, reason) in rows {
        for field in [one, two, relationship, "20000101", "20991231"] {
            out.push_str(field);
            out.push('\t');
        }
        out.push_str(reason);
        out.push('\n');
    }
    out
}

/// `RELATIONSHIP.csv`.
#[must_use]
pub fn relationship() -> String {
    "relationship_id\trelationship_name\tis_hierarchical\tdefines_ancestry\treverse_relationship_id\trelationship_concept_id\n\
     Is a\tIs a\t1\t1\tSubsumes\t9000200\n\
     Subsumes\tSubsumes\t1\t1\tIs a\t9000201\n\
     Maps to\tNon-standard to Standard map (OMOP)\t0\t0\tMapped from\t9000202\n\
     Mapped from\tStandard to Non-standard map (OMOP)\t0\t0\tMaps to\t9000203\n"
        .to_owned()
}

/// `VOCABULARY.csv`, with the `None` row naming the release.
#[must_use]
pub fn vocabulary() -> String {
    format!(
        "vocabulary_id\tvocabulary_name\tvocabulary_reference\tvocabulary_version\tvocabulary_concept_id\n\
         None\tOMOP Standardized Vocabularies\tOMOP generated\t{RELEASE}\t9000300\n\
         LOINC\tExample observation codes\thttps://example.org/loinc\t9.99\t9000301\n\
         EXAMPLE\tExample vocabulary\thttps://example.org/example\t1\t9000302\n\
         RESTRICTED\tExample restricted vocabulary\thttps://example.org/restricted\t1\t9000303\n"
    )
}

/// `DOMAIN.csv`.
#[must_use]
pub fn domain() -> String {
    "domain_id\tdomain_name\tdomain_concept_id\n\
     Measurement\tMeasurement\t9000400\n\
     Drug\tDrug\t9000401\n\
     Procedure\tProcedure\t9000402\n\
     Language\tLanguage\t9000403\n"
        .to_owned()
}

/// `CONCEPT_CLASS.csv`.
#[must_use]
pub fn concept_class() -> String {
    "concept_class_id\tconcept_class_name\tconcept_class_concept_id\n\
     Lab Test\tLab Test\t9000500\n\
     Ingredient\tIngredient\t9000501\n\
     Branded Drug Form\tBranded Drug Form\t9000502\n\
     Procedure\tProcedure\t9000503\n\
     Language\tLanguage\t9000504\n"
        .to_owned()
}

/// The FHIR systems a site states for the export: `EXAMPLE` has none, and
/// `RESTRICTED` is left unstated.
pub const SYSTEMS: &str = "vocabulary_id,system\nLOINC,http://loinc.org\nEXAMPLE,\n";

/// Writes the export under `root`, one file per table, as Athena names them.
///
/// # Errors
///
/// Returns the I/O error when a file cannot be written.
pub fn write_export(root: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(root)?;
    std::fs::write(root.join("CONCEPT.csv"), concept())?;
    std::fs::write(root.join("CONCEPT_SYNONYM.csv"), concept_synonym())?;
    std::fs::write(
        root.join("CONCEPT_RELATIONSHIP.csv"),
        concept_relationship(),
    )?;
    std::fs::write(root.join("RELATIONSHIP.csv"), relationship())?;
    std::fs::write(root.join("VOCABULARY.csv"), vocabulary())?;
    std::fs::write(root.join("DOMAIN.csv"), domain())?;
    std::fs::write(root.join("CONCEPT_CLASS.csv"), concept_class())
}

/// Builds the export into an artifact directory, with the systems of
/// [`SYSTEMS`].
///
/// # Errors
///
/// Returns an I/O error wrapping the build failure.
pub fn write_artifact(dir: &Path) -> std::io::Result<()> {
    let export = tempfile::tempdir()?;
    write_export(export.path())?;
    let systems = Systems::parse(SYSTEMS).map_err(std::io::Error::other)?;
    ferroterm_build::omop::build(export.path(), None, &[], &systems, dir)
        .map(|_| ())
        .map_err(std::io::Error::other)
}
