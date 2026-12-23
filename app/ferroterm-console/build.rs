// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1
//! Emits the evidence the console ships, from the repository's own committed
//! files, and what Help's About states of this build (`src/about.rs`).
//!
//! The evidence screen states figures about this build: how many cases of the
//! HL7 terminology ecosystem suite each mode passes, and the latency bars the
//! project claims with what one run measured. None of them is
//! written into a source file. This script reads the committed artifacts,
//! checks them against each other, and writes the constant `src/evidence.rs`
//! includes.
//!
//! A missing file, a mode table this script cannot read, or a pass list that
//! disagrees with that table stops the build, the way the server's own build
//! script refuses a bundle it cannot read: the generated source carries a
//! `compile_error!` naming what went wrong, so a stale or absent figure never
//! ships.
//!
//! The output is a `const` rather than a JSON document read at run time.
//! The figures are fixed when the binary is built, and a constant leaves no
//! decode failure for the screen to have to render.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

/// The committed pass lists and the README that records what each mode ran.
const CONFORMANCE_DIRECTORY: &str = "conformance/tx-ecosystem";

/// The latency claims and the machine that measured them.
const BARS_FILE: &str = "bench/bars.json";

/// The header the mode table carries, cell for cell.
///
/// The table is found by its header rather than by position, so a second
/// table in the file is never mistaken for it and a renamed column stops the
/// build instead of silently emitting nothing.
const MODE_TABLE_HEADER: [&str; 6] = [
    "mode",
    "surface",
    "pass list",
    "passed of ran",
    "needs",
    "open failures",
];

/// Reads the committed evidence and writes what the binary carries.
#[expect(
    clippy::disallowed_methods,
    reason = "a build script reads what Cargo sets in its environment"
)]
fn main() {
    let Some(out_dir) = std::env::var_os("OUT_DIR") else {
        println!("cargo::warning=OUT_DIR is unset, so the evidence cannot be written");
        return;
    };
    let source = match assemble() {
        Ok(evidence) => evidence,
        Err(reason) => refusal(&reason),
    };
    let path = Path::new(&out_dir).join("evidence.rs");
    if let Err(error) = fs::write(&path, source) {
        println!("cargo::warning=cannot write {}: {error}", path.display());
    }
    let about = match workspace_root().and_then(|root| about(&root)) {
        Ok(about) => about,
        Err(reason) => format!(
            "compile_error!({reason:?});\n\
             /// The build this script could not read.\n\
             const ABOUT: About = About {{ commit: \"\", built: \"\", notes: &[], components: &[] }};\n"
        ),
    };
    let path = Path::new(&out_dir).join("about.rs");
    if let Err(error) = fs::write(&path, about) {
        println!("cargo::warning=cannot write {}: {error}", path.display());
    }
}

/// The components Help's About names, each with the file that pins it.
const COMPONENTS: [(&str, &str); 4] = [
    ("laravel-rust", "Cargo.lock"),
    ("ferrohealth-session", "Cargo.lock"),
    ("@ferrohealth/ui", "app/ferroterm-console/package.json"),
    ("react", "app/ferroterm-console/package.json"),
];

/// What Help's About states of this build: the commit, the build date and
/// the versions of the components the console is built on.
///
/// The commit is `FERROTERM_GIT_SHA`, else the `GITHUB_SHA` of the release
/// runner, and the build date is `SOURCE_DATE_EPOCH` (the reproducible-builds
/// convention, <https://reproducible-builds.org/specs/source-date-epoch/>).
/// A build that names neither states none; a component this script cannot
/// find stops the build.
#[expect(
    clippy::disallowed_methods,
    reason = "a build script reads what Cargo sets in its environment"
)]
fn about(root: &Path) -> Result<String, String> {
    for name in ["FERROTERM_GIT_SHA", "GITHUB_SHA", "SOURCE_DATE_EPOCH"] {
        println!("cargo::rerun-if-env-changed={name}");
    }
    let commit = std::env::var("FERROTERM_GIT_SHA")
        .or_else(|_unset| std::env::var("GITHUB_SHA"))
        .unwrap_or_default();
    let built = match std::env::var("SOURCE_DATE_EPOCH") {
        Ok(epoch) => date_of(epoch.trim())?,
        Err(_unset) => String::new(),
    };
    let release = std::env::var("CARGO_PKG_VERSION")
        .map_err(|error| format!("cargo sets CARGO_PKG_VERSION: {error}"))?;
    let mut notes = String::new();
    for change in changes(&read(root, "CHANGELOG.md")?, &release) {
        line(&mut notes, &format!("        {change:?},"));
    }
    let mut components = String::new();
    for (name, file) in COMPONENTS {
        let version = if file.ends_with("Cargo.lock") {
            locked(&read(root, file)?, name)
        } else {
            pinned(&read(root, file)?, name)
        }
        .ok_or_else(|| format!("{file} pins no version of {name}"))?;
        line(
            &mut components,
            &format!("        Component {{ name: {name:?}, version: {version:?} }},"),
        );
    }
    Ok(format!(
        "/// What this build read of its commit, its date and its components.\n\
         const ABOUT: About = About {{\n\
         \x20   commit: {:?},\n\
         \x20   built: {built:?},\n\
         \x20   notes: &[\n{notes}    ],\n\
         \x20   components: &[\n{components}    ],\n\
         }};\n",
        commit.trim()
    ))
}

/// The changes the changelog lists for `release`, each as the first sentence
/// of its entry, or none when the changelog has no such heading yet.
fn changes(changelog: &str, release: &str) -> Vec<String> {
    let heading = format!("## [{release}]");
    let section = changelog
        .lines()
        .skip_while(|line| !line.starts_with(&heading))
        .skip(1)
        .take_while(|line| !line.starts_with("## "));
    let mut entries: Vec<String> = Vec::new();
    // Whether the lines read belong to the entry above them, which a nested
    // list, a heading and an empty line end.
    let mut open = false;
    for line in section {
        if let Some(entry) = line.strip_prefix("- ") {
            entries.push(entry.trim().to_owned());
            open = true;
        } else if let Some(rest) = line
            .strip_prefix("  ")
            .filter(|rest| open && !rest.trim_start().starts_with("- "))
            && let Some(entry) = entries.last_mut()
        {
            entry.push(' ');
            entry.push_str(rest.trim());
        } else {
            open = false;
        }
    }
    entries.iter().map(|entry| first_sentence(entry)).collect()
}

/// The text of `entry` up to its first full stop before a capital or a code
/// span, or all of it.
fn first_sentence(entry: &str) -> String {
    let end = entry.match_indices(". ").find_map(|(at, stop)| {
        let after = at.checked_add(stop.len())?;
        entry
            .get(after..)?
            .starts_with(|next: char| next.is_uppercase() || next == '`')
            .then_some(at)
    });
    match end.and_then(|at| entry.get(..=at)) {
        Some(sentence) => sentence.to_owned(),
        None => entry.to_owned(),
    }
}

/// The version `Cargo.lock` records for the package `name`.
fn locked(lock: &str, name: &str) -> Option<String> {
    let entry = format!("name = \"{name}\"\nversion = \"");
    let rest = lock.split(&entry).nth(1)?;
    rest.split('"').next().map(str::to_owned)
}

/// The version `package.json` pins for the dependency `name`.
#[expect(
    clippy::disallowed_types,
    reason = "the build script reads the committed package manifest by path"
)]
fn pinned(manifest: &str, name: &str) -> Option<String> {
    let manifest: serde_json::Value = serde_json::from_str(manifest).ok()?;
    ["dependencies", "devDependencies"]
        .iter()
        .find_map(|table| manifest.get(table)?.get(name)?.as_str())
        .map(str::to_owned)
}

/// The UTC date, as `YYYY-MM-DD`, of a count of seconds since the epoch.
///
/// The civil date of a day count follows Howard Hinnant's `civil_from_days`
/// (<https://howardhinnant.github.io/date_algorithms.html#civil_from_days>).
#[expect(
    clippy::integer_division,
    reason = "the civil calendar counts whole days, months and years"
)]
fn date_of(epoch: &str) -> Result<String, String> {
    let seconds: i64 = epoch
        .parse()
        .map_err(|error| format!("SOURCE_DATE_EPOCH is no count of seconds: {error}"))?;
    let days = seconds.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    Ok(format!("{year:04}-{month:02}-{day:02}"))
}

/// The generated source, refusing to compile, with `reason` as the failure.
///
/// The empty constant keeps the crate's own module type-checking, so the one
/// diagnostic a reader sees is the reason this script could not read a figure.
fn refusal(reason: &str) -> String {
    format!(
        "compile_error!({reason:?});\n\
         /// The evidence this build could not read.\n\
         const EVIDENCE: Evidence = Evidence {{\n\
         \x20   release: \"\",\n\
         \x20   conformance: Conformance {{ modes: &[] }},\n\
         \x20   latency: Latency {{ machine: \"\", bars: &[] }},\n\
         }};\n"
    )
}

/// Assembles the whole constant out of the committed files.
#[expect(
    clippy::disallowed_methods,
    reason = "a build script reads what Cargo sets in its environment"
)]
fn assemble() -> Result<String, String> {
    let root = workspace_root()?;
    let release = std::env::var("CARGO_PKG_VERSION")
        .map_err(|error| format!("cargo sets CARGO_PKG_VERSION: {error}"))?;
    let conformance = conformance(&root)?;
    let latency = latency(&root)?;
    Ok(format!(
        "/// The evidence this build read out of the repository's committed files.\n\
         const EVIDENCE: Evidence = Evidence {{\n\
         \x20   release: {release:?},\n\
         {conformance}{latency}}};\n"
    ))
}

/// The workspace root, two levels above this crate.
#[expect(
    clippy::disallowed_methods,
    reason = "a build script reads what Cargo sets in its environment"
)]
fn workspace_root() -> Result<PathBuf, String> {
    let manifest = std::env::var("CARGO_MANIFEST_DIR")
        .map_err(|error| format!("cargo sets CARGO_MANIFEST_DIR: {error}"))?;
    Path::new(&manifest)
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("{manifest} does not sit two levels below the workspace root"))
}

/// Reads a committed file, and watches it for the next build.
fn read(root: &Path, relative: &str) -> Result<String, String> {
    let path = root.join(relative);
    println!("cargo:rerun-if-changed={}", path.display());
    fs::read_to_string(&path).map_err(|error| {
        format!(
            "the evidence screen states figures from {relative}, which did not read: {error}. \
             The emitter stops rather than shipping a figure with no source."
        )
    })
}

/// Appends one line to the constant being written.
fn line(out: &mut String, text: &str) {
    out.push_str(text);
    out.push('\n');
}

/// The suite modes, their pass counts, and how many cases each run covered.
fn conformance(root: &Path) -> Result<String, String> {
    let total_source = format!("{CONFORMANCE_DIRECTORY}/total.txt");
    let total = read(root, &total_source)?;
    let total: u32 = total
        .trim()
        .parse()
        .map_err(|error| format!("{total_source} records the suite's case count: {error}"))?;

    let table_source = format!("{CONFORMANCE_DIRECTORY}/README.md");
    let readme = read(root, &table_source)?;
    let rows = mode_rows(&readme, &table_source)?;
    if rows.is_empty() {
        return Err(format!(
            "{table_source} carries no mode table row, so the screen would state nothing"
        ));
    }

    let mut out = String::new();
    line(&mut out, "    conformance: Conformance {");
    line(&mut out, "        modes: &[");
    for row in rows {
        line(&mut out, &mode(root, &table_source, total, &row)?);
    }
    line(&mut out, "        ],");
    line(&mut out, "    },");
    Ok(out)
}

/// One row of the mode table.
struct ModeRow {
    /// The suite mode the run selected.
    mode: String,
    /// The served FHIR root the run drove.
    surface: String,
    /// The committed pass list, by file name.
    list: String,
    /// How many cases the run passed.
    passed: u32,
    /// How many cases the run ran.
    ran: u32,
    /// The content the mode needs beyond what the runner supplies.
    needs: String,
}

/// Reads every row of the mode table out of the README.
fn mode_rows(readme: &str, path: &str) -> Result<Vec<ModeRow>, String> {
    let header = MODE_TABLE_HEADER.to_vec();
    let mut lines = readme
        .lines()
        .skip_while(|line| cells(line).as_ref() != Some(&header));
    if lines.next().is_none() {
        return Err(format!(
            "{path} carries no table headed {}, which is where the pass counts live",
            header.join(" | ")
        ));
    }
    // The alignment row under the header.
    lines.next();
    let mut rows = Vec::new();
    for line in lines {
        let Some(cells) = cells(line) else {
            break;
        };
        if cells.len() != MODE_TABLE_HEADER.len() {
            return Err(format!(
                "{path}: a mode row has {} cells and the header has {}: {line}",
                cells.len(),
                MODE_TABLE_HEADER.len()
            ));
        }
        rows.push(mode_row(&cells, path, line)?);
    }
    Ok(rows)
}

/// The cells of a markdown table row, trimmed, or `None` for any other line.
fn cells(line: &str) -> Option<Vec<&str>> {
    let inner = line.trim().strip_prefix('|')?.strip_suffix('|')?;
    Some(inner.split('|').map(str::trim).collect())
}

/// One row, with the backticks the markdown wraps its values in removed.
fn mode_row(cells: &[&str], path: &str, line: &str) -> Result<ModeRow, String> {
    let plain = |index: usize| -> Result<String, String> {
        cells
            .get(index)
            .map(|cell| cell.trim_matches('`').to_owned())
            .ok_or_else(|| format!("{path}: {line} has no cell {index}"))
    };
    let counted = plain(3)?;
    let (passed, ran) = counted.split_once(" of ").ok_or_else(|| {
        format!("{path}: the passed-of-ran cell reads `{counted}`, not `<passed> of <ran>`: {line}")
    })?;
    let number = |text: &str| -> Result<u32, String> {
        text.trim()
            .parse()
            .map_err(|error| format!("{path}: `{text}` is no case count: {error}"))
    };
    Ok(ModeRow {
        mode: plain(0)?,
        surface: plain(1)?,
        list: plain(2)?,
        passed: number(passed)?,
        ran: number(ran)?,
        needs: plain(4)?,
    })
}

/// One mode, checked against the pass list it names.
///
/// The count the table states and the count the list holds are two records of
/// the same fact, so the screen states it only when they agree.
fn mode(root: &Path, table: &str, total: u32, row: &ModeRow) -> Result<String, String> {
    let source = format!("{CONFORMANCE_DIRECTORY}/{}", row.list);
    let list = read(root, &source)?;
    let listed = list.lines().filter(|line| !line.trim().is_empty()).count();
    let listed = u32::try_from(listed)
        .map_err(|error| format!("{source} lists more cases than fit a u32: {error}"))?;
    if listed != row.passed {
        return Err(format!(
            "{source} lists {listed} passing cases and {table} says {}. The evidence screen \
             states both, so they agree or the build stops.",
            row.passed
        ));
    }
    if row.mode == "general" && row.ran != total {
        return Err(format!(
            "{table} says the general mode ran {} cases and total.txt says {total}",
            row.ran
        ));
    }
    let name = &row.mode;
    let surface = &row.surface;
    let passed = row.passed;
    let ran = row.ran;
    let needs = &row.needs;
    Ok(format!(
        "            Mode {{ name: {name:?}, surface: {surface:?}, passed: {passed}, ran: {ran}, needs: {needs:?} }},"
    ))
}

/// The latency claims, with the measurement each one has beside it.
#[expect(
    clippy::disallowed_types,
    reason = "the build script reads the committed benchmark JSON by path"
)]
fn latency(root: &Path) -> Result<String, String> {
    let text = read(root, BARS_FILE)?;
    let document: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("{BARS_FILE} is no JSON: {error}"))?;
    let machine = string(&document, "machine", BARS_FILE)?;
    let listed = document
        .get("bars")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| format!("{BARS_FILE} carries no `bars` array"))?;
    if listed.is_empty() {
        return Err(format!("{BARS_FILE} claims no latency bar"));
    }
    let mut out = String::new();
    line(&mut out, "    latency: Latency {");
    line(&mut out, &format!("        machine: {machine:?},"));
    line(&mut out, "        bars: &[");
    for bar in listed {
        let bench = string(bar, "bench", BARS_FILE)?;
        let max = number(bar, "max_us", BARS_FILE)?;
        let measured = number(bar, "measured_us", BARS_FILE)?;
        line(
            &mut out,
            &format!(
                "            LatencyBar {{ bench: {bench:?}, max_us: {max}, measured_us: {measured} }},"
            ),
        );
    }
    line(&mut out, "        ],");
    line(&mut out, "    },");
    Ok(out)
}

/// A string field of a committed JSON document.
#[expect(
    clippy::disallowed_types,
    reason = "the build script reads the committed benchmark JSON by path"
)]
fn string(value: &serde_json::Value, field: &str, path: &str) -> Result<String, String> {
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("{path} carries no string `{field}`"))
}

/// A whole-number field of a committed JSON document.
#[expect(
    clippy::disallowed_types,
    reason = "the build script reads the committed benchmark JSON by path"
)]
fn number(value: &serde_json::Value, field: &str, path: &str) -> Result<u64, String> {
    value
        .get(field)
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| format!("{path} carries no whole number `{field}`"))
}
