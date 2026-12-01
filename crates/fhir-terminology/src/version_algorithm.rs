// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The latest version of a canonical resource.
//!
//! FHIR R5 references.html §2.1.3.0.7 "Choosing the right Canonical
//! Reference" asks for "the latest version approved for production use",
//! compared by the algorithm the resource declares in `versionAlgorithm[x]`
//! (<https://hl7.org/fhir/R5/references.html#versions>).
//!
//! The algorithms are the codes of `http://hl7.org/fhir/version-algorithm`
//! (<https://hl7.org/fhir/R5/codesystem-version-algorithm.html>; R6 adds
//! `major-minor`, `sct-url` and `us-date`).

use std::cmp::Ordering;

/// The code system of the `versionAlgorithm[x]` codes.
pub const SYSTEM: &str = "http://hl7.org/fhir/version-algorithm";

/// The R4 and R4B cross-version extensions that carry `versionAlgorithm[x]`.
///
/// They follow the `extension-[Path]` pattern, whose path is the element id
/// (<https://hl7.org/fhir/R5/versions.html#extensions>, §2.1.7.0.7), for the
/// three canonical resources a terminology server holds.
pub const EXTENSIONS: [&str; 6] = [
    "http://hl7.org/fhir/5.0/StructureDefinition/extension-CodeSystem.versionAlgorithm[x]",
    "http://hl7.org/fhir/5.0/StructureDefinition/extension-CodeSystem.versionAlgorithm",
    "http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.versionAlgorithm[x]",
    "http://hl7.org/fhir/5.0/StructureDefinition/extension-ValueSet.versionAlgorithm",
    "http://hl7.org/fhir/5.0/StructureDefinition/extension-ConceptMap.versionAlgorithm[x]",
    "http://hl7.org/fhir/5.0/StructureDefinition/extension-ConceptMap.versionAlgorithm",
];

/// The module id of the SNOMED CT International Edition, the edition THO
/// SNOMEDCT.html names when a server has no other default edition
/// (<https://terminology.hl7.org/SNOMEDCT.html>, "Versions").
const INTERNATIONAL_EDITION: &str = "900000000000207008";

/// One code of `http://hl7.org/fhir/version-algorithm`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionAlgorithm {
    /// `semver`: semantic versioning (<https://semver.org/>).
    Semver,
    /// `integer`: integers, ordered numerically.
    Integer,
    /// `alpha`: an alphabetic sort, case and accent insensitive.
    Alpha,
    /// `date`: an ISO date or date and time, possibly partial.
    Date,
    /// `natural`: the natural order sort of naturalordersort.org.
    Natural,
    /// `major-minor`: two integers separated by a `.` (R6).
    MajorMinor,
    /// `sct-url`: a SNOMED CT edition version URI (R6).
    SctUrl,
    /// `us-date`: `MMDDYYYY`, with or without separators (R6).
    UsDate,
}

impl VersionAlgorithm {
    /// The algorithm a `version-algorithm` code names, else `None`.
    #[must_use]
    pub fn parse(code: &str) -> Option<Self> {
        Some(match code {
            "semver" => Self::Semver,
            "integer" => Self::Integer,
            "alpha" => Self::Alpha,
            "date" => Self::Date,
            "natural" => Self::Natural,
            "major-minor" => Self::MajorMinor,
            "sct-url" => Self::SctUrl,
            "us-date" => Self::UsDate,
            _ => return None,
        })
    }

    /// The algorithm a `versionAlgorithm` Coding names: its `code` under the
    /// `version-algorithm` system, or with no system stated.
    #[must_use]
    pub fn from_coding(system: Option<&str>, code: Option<&str>) -> Option<Self> {
        if system.is_some_and(|system| system != SYSTEM) {
            return None;
        }
        Self::parse(code?)
    }

    /// The code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Semver => "semver",
            Self::Integer => "integer",
            Self::Alpha => "alpha",
            Self::Date => "date",
            Self::Natural => "natural",
            Self::MajorMinor => "major-minor",
            Self::SctUrl => "sct-url",
            Self::UsDate => "us-date",
        }
    }

    /// Orders `a` and `b` under this algorithm; `None` when either is not a
    /// version of its form, or the algorithm does not order the two.
    #[must_use]
    pub fn compare(self, a: &str, b: &str) -> Option<Ordering> {
        match self {
            Self::Semver => Some(Semver::parse(a)?.cmp(&Semver::parse(b)?)),
            Self::Integer => Some(integer(a)?.cmp(&integer(b)?)),
            Self::Alpha => Some(alpha_key(a).cmp(&alpha_key(b))),
            Self::Date => Some(date(a)?.cmp(&date(b)?)),
            Self::Natural => Some(natural(a, b)),
            Self::MajorMinor => Some(major_minor(a)?.cmp(&major_minor(b)?)),
            Self::SctUrl => {
                let (a_module, a_date) = sct_url(a)?;
                let (b_module, b_date) = sct_url(b)?;
                (a_module == b_module).then(|| a_date.cmp(b_date))
            }
            Self::UsDate => Some(us_date(a)?.cmp(&us_date(b)?)),
        }
    }

    /// Whether `version` is a version of this algorithm's form.
    fn admits(self, version: &str) -> bool {
        self.compare(version, version).is_some()
    }
}

/// The coded `versionAlgorithm[x]` a generated resource declares: the element
/// in R5 and R6 (`element, module, file, choice type, resource`), the
/// cross-version extension in R4 and R4B (`extension, module, resource`).
macro_rules! declared_algorithm {
    (element, $module:ident, $file:ident, $choice:ident, $resource:expr) => {
        match &$resource.version_algorithm {
            Some(fhir_types::$module::$file::$choice::Coding(coding)) => {
                $crate::version_algorithm::VersionAlgorithm::from_coding(
                    coding.system.as_ref().and_then(|s| s.value.as_deref()),
                    coding.code.as_ref().and_then(|c| c.value.as_deref()),
                )
            }
            _ => None,
        }
    };
    (extension, $module:ident, $resource:expr) => {
        $resource
            .extension
            .iter()
            .filter(|x| $crate::version_algorithm::EXTENSIONS.contains(&x.url.as_str()))
            .find_map(|x| match &x.value {
                Some(fhir_types::$module::extension::ExtensionValue::Coding(coding)) => {
                    $crate::version_algorithm::VersionAlgorithm::from_coding(
                        coding.system.as_ref().and_then(|s| s.value.as_deref()),
                        coding.code.as_ref().and_then(|c| c.value.as_deref()),
                    )
                }
                _ => None,
            })
    };
}
pub(crate) use declared_algorithm;

/// One version a canonical URL resolves to, with what the choice reads.
#[derive(Debug, Clone, Copy)]
pub struct Candidate<'a> {
    /// `version`.
    pub version: &'a str,
    /// `status` (`draft`, `active`, `retired`, `unknown`), when known.
    pub status: Option<&'a str>,
    /// `versionAlgorithm[x]`, when the resource declares a coded one.
    pub algorithm: Option<VersionAlgorithm>,
}

/// The index of the latest of `candidates`, or `None` when there are none.
///
/// The latest is "the latest version approved for production use"
/// (<https://hl7.org/fhir/R5/references.html#versions>, §2.1.3.0.7), so an
/// `active` candidate is chosen over any other status. The candidates are
/// ordered by the `versionAlgorithm[x]` they declare when they agree on one,
/// a version of that form ranking above one that is not. Where none is
/// declared and every version is a SNOMED CT edition version URI, the
/// algorithm is `sct-url`, as servers "MAY choose to guess the algorithm";
/// under it the International Edition's versions are chosen when it is
/// loaded (<https://terminology.hl7.org/SNOMEDCT.html>, "Versions").
#[must_use]
pub fn latest(candidates: &[Candidate<'_>]) -> Option<usize> {
    let active = candidates
        .iter()
        .any(|candidate| candidate.status == Some("active"));
    let mut pool: Vec<usize> = (0..candidates.len())
        .filter(|&index| {
            !active
                || candidates
                    .get(index)
                    .is_some_and(|candidate| candidate.status == Some("active"))
        })
        .collect();
    let algorithm = agreed(candidates, &pool).or_else(|| {
        pool.iter()
            .all(|&index| {
                candidates
                    .get(index)
                    .is_some_and(|candidate| sct_url(candidate.version).is_some())
            })
            .then_some(VersionAlgorithm::SctUrl)
    });
    if algorithm == Some(VersionAlgorithm::SctUrl) {
        let international: Vec<usize> = pool
            .iter()
            .copied()
            .filter(|&index| {
                candidates.get(index).is_some_and(|candidate| {
                    sct_url(candidate.version)
                        .is_some_and(|(module, _)| module == INTERNATIONAL_EDITION)
                })
            })
            .collect();
        if !international.is_empty() {
            pool = international;
        }
    }
    pool.into_iter().max_by(|&a, &b| {
        let (Some(a), Some(b)) = (candidates.get(a), candidates.get(b)) else {
            return Ordering::Equal;
        };
        order(algorithm, a.version, b.version)
    })
}

/// Orders two versions under `algorithm`, falling back to
/// [`crate::versioned::version_order`] where the algorithm does not decide.
#[must_use]
pub fn order(algorithm: Option<VersionAlgorithm>, a: &str, b: &str) -> Ordering {
    let decided =
        algorithm.and_then(
            |algorithm| match (algorithm.admits(a), algorithm.admits(b)) {
                (true, true) => algorithm.compare(a, b).filter(|ordering| ordering.is_ne()),
                (true, false) => Some(Ordering::Greater),
                (false, true) => Some(Ordering::Less),
                (false, false) => None,
            },
        );
    // NOTE: with no algorithm declared a server "MAY ... use their own default logic"
    // (<https://hl7.org/fhir/R5/references.html#versions>): ours orders dot-separated
    // segments, numerically where both are numbers, so 2.10 follows 2.9.
    decided.unwrap_or_else(|| crate::versioned::version_order(a, b))
}

/// The algorithm every candidate in `pool` that declares one declares, when
/// they agree.
fn agreed(candidates: &[Candidate<'_>], pool: &[usize]) -> Option<VersionAlgorithm> {
    let mut declared = pool
        .iter()
        .filter_map(|&index| candidates.get(index)?.algorithm);
    let first = declared.next()?;
    declared.all(|other| other == first).then_some(first)
}

/// A semantic version (<https://semver.org/>, §2, §9 and §10).
#[derive(Debug, PartialEq, Eq)]
struct Semver<'a> {
    core: [u64; 3],
    pre: Vec<&'a str>,
}

impl<'a> Semver<'a> {
    fn parse(text: &'a str) -> Option<Self> {
        let text = text.split_once('+').map_or(text, |(version, _)| version);
        let (core_text, pre_text) = match text.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (text, None),
        };
        let mut parts = core_text.split('.');
        let core = [
            numeric_identifier(parts.next()?)?,
            numeric_identifier(parts.next()?)?,
            numeric_identifier(parts.next()?)?,
        ];
        if parts.next().is_some() {
            return None;
        }
        let pre = match pre_text {
            Some(pre) => {
                let identifiers: Vec<&str> = pre.split('.').collect();
                let valid = identifiers.iter().all(|identifier| {
                    !identifier.is_empty()
                        && identifier
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-')
                        && (!identifier.chars().all(|c| c.is_ascii_digit())
                            || numeric_identifier(identifier).is_some())
                });
                if !valid {
                    return None;
                }
                identifiers
            }
            None => Vec::new(),
        };
        Some(Self { core, pre })
    }
}

impl Ord for Semver<'_> {
    // NOTE: semver.org §11: the core numerically, then a version with a pre-release
    // below the one without, then the pre-release identifiers one by one.
    fn cmp(&self, other: &Self) -> Ordering {
        self.core
            .cmp(&other.core)
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => {
                    for (a, b) in self.pre.iter().zip(&other.pre) {
                        let ordering = match (a.parse::<u64>(), b.parse::<u64>()) {
                            (Ok(a), Ok(b)) => a.cmp(&b),
                            (Ok(_), Err(_)) => Ordering::Less,
                            (Err(_), Ok(_)) => Ordering::Greater,
                            (Err(_), Err(_)) => a.cmp(b),
                        };
                        if ordering.is_ne() {
                            return ordering;
                        }
                    }
                    self.pre.len().cmp(&other.pre.len())
                }
            })
    }
}

impl PartialOrd for Semver<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// A numeric identifier: digits with no leading zero (semver.org §2).
fn numeric_identifier(text: &str) -> Option<u64> {
    if text.is_empty()
        || !text.chars().all(|c| c.is_ascii_digit())
        || (text.len() > 1 && text.starts_with('0'))
    {
        return None;
    }
    text.parse().ok()
}

/// An integer version.
fn integer(text: &str) -> Option<i128> {
    text.trim().parse().ok()
}

/// `MAJOR.MINOR`, two integers.
fn major_minor(text: &str) -> Option<(u64, u64)> {
    let (major, minor) = text.split_once('.')?;
    let digits = |part: &str| {
        (!part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
            .then(|| part.parse::<u64>().ok())
            .flatten()
    };
    Some((digits(major)?, digits(minor)?))
}

/// The case and accent insensitive key of an `alpha` version.
fn alpha_key(text: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    text.nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

/// An ISO date or date and time, possibly partial, with or without
/// separators: its fields as far as it states them.
fn date(text: &str) -> Option<Vec<u32>> {
    let (date_part, time_part) = match text.split_once(['T', ' ']) {
        Some((date, time)) => (date, Some(time)),
        None => (text, None),
    };
    let digits: String = date_part.chars().filter(|c| *c != '-').collect();
    if !digits.chars().all(|c| c.is_ascii_digit()) || !matches!(digits.len(), 4 | 6 | 8) {
        return None;
    }
    let mut fields = fixed_fields(&digits)?;
    if let Some(time) = time_part {
        let clock: String = time
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == ':')
            .filter(|c| *c != ':')
            .collect();
        if digits.len() != 8 || !matches!(clock.len(), 2 | 4 | 6) {
            return None;
        }
        fields.extend(fixed_fields(&format!("0000{clock}"))?.into_iter().skip(1));
    }
    Some(fields)
}

/// `YYYY`, then two-digit fields, read from an all-digit string.
fn fixed_fields(digits: &str) -> Option<Vec<u32>> {
    let mut fields = vec![digits.get(0..4)?.parse().ok()?];
    let mut at = 4;
    while at < digits.len() {
        fields.push(digits.get(at..at + 2)?.parse().ok()?);
        at += 2;
    }
    Some(fields)
}

/// `MMDDYYYY`, with or without separators, as `(year, month, day)`.
fn us_date(text: &str) -> Option<(u32, u32, u32)> {
    let parts: Vec<&str> = text.split(['/', '-', '.']).collect();
    let (month, day, year) = match parts.as_slice() {
        [all] if all.len() == 8 => (all.get(0..2)?, all.get(2..4)?, all.get(4..8)?),
        [month, day, year] if year.len() == 4 => (*month, *day, *year),
        _ => return None,
    };
    let number = |part: &str| {
        (!part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
            .then(|| part.parse::<u32>().ok())
            .flatten()
    };
    let (month, day, year) = (number(month)?, number(day)?, number(year)?);
    ((1..=12).contains(&month) && (1..=31).contains(&day)).then_some((year, month, day))
}

/// A SNOMED CT edition version URI as its module and release date
/// (<https://terminology.hl7.org/SNOMEDCT.html>, "Versions").
fn sct_url(text: &str) -> Option<(&str, &str)> {
    let rest = text
        .strip_prefix("http://snomed.info/sct/")
        .or_else(|| text.strip_prefix("http://snomed.info/xsct/"))?;
    let (module, date) = rest.split_once("/version/")?;
    let digits = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    (digits(module) && date.len() == 8 && digits(date)).then_some((module, date))
}

/// The natural order of naturalordersort.org: "the space character sorts
/// before numbers; numbers sort before non-numbers. Numbers sort in numerical
/// order; leading zeroes ... are ignored, except as a tie-breaker".
fn natural(a: &str, b: &str) -> Ordering {
    let mut left = a.chars().peekable();
    let mut right = b.chars().peekable();
    let mut tie = Ordering::Equal;
    loop {
        match (left.peek().copied(), right.peek().copied()) {
            (None, None) => return tie,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let x = run(&mut left);
                let y = run(&mut right);
                let (x_value, y_value) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                let ordering = x_value
                    .len()
                    .cmp(&y_value.len())
                    .then_with(|| x_value.cmp(y_value));
                if ordering.is_ne() {
                    return ordering;
                }
                if tie.is_eq() {
                    tie = x.len().cmp(&y.len());
                }
            }
            (Some(x), Some(y)) => {
                let ordering = class(x)
                    .cmp(&class(y))
                    .then_with(|| x.to_lowercase().cmp(y.to_lowercase()));
                if ordering.is_ne() {
                    return ordering;
                }
                if tie.is_eq() {
                    tie = x.cmp(&y);
                }
                left.next();
                right.next();
            }
        }
    }
}

/// A run of ASCII digits.
fn run(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> String {
    let mut digits = String::new();
    while let Some(c) = chars.next_if(char::is_ascii_digit) {
        digits.push(c);
    }
    digits
}

/// The rank of a character's class: a space, a digit, anything else.
fn class(c: char) -> u8 {
    match c {
        ' ' => 0,
        c if c.is_ascii_digit() => 1,
        _ => 2,
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::{Candidate, VersionAlgorithm, latest, order};

    fn sorted(algorithm: VersionAlgorithm, versions: &[&str]) -> Vec<String> {
        let mut out: Vec<&str> = versions.to_vec();
        out.sort_by(|a, b| order(Some(algorithm), a, b));
        out.into_iter().map(str::to_owned).collect()
    }

    #[test]
    fn every_code_of_the_code_system_parses_and_round_trips() {
        for code in [
            "semver",
            "integer",
            "alpha",
            "date",
            "natural",
            "major-minor",
            "sct-url",
            "us-date",
        ] {
            let algorithm = VersionAlgorithm::parse(code).expect("a code");
            assert_eq!(algorithm.code(), code);
        }
        assert_eq!(VersionAlgorithm::parse("fhirpath"), None);
        assert_eq!(
            VersionAlgorithm::from_coding(Some(super::SYSTEM), Some("date")),
            Some(VersionAlgorithm::Date)
        );
        assert_eq!(
            VersionAlgorithm::from_coding(Some("http://example.org"), Some("date")),
            None
        );
    }

    // semver.org §11: "1.0.0-alpha < 1.0.0-alpha.1 < 1.0.0-alpha.beta < 1.0.0-beta
    // < 1.0.0-beta.2 < 1.0.0-beta.11 < 1.0.0-rc.1 < 1.0.0".
    #[test]
    fn semver_orders_by_precedence() {
        assert_eq!(
            sorted(
                VersionAlgorithm::Semver,
                &[
                    "1.0.0",
                    "1.0.0-rc.1",
                    "1.0.0-beta.11",
                    "1.0.0-beta.2",
                    "1.0.0-beta",
                    "1.0.0-alpha.beta",
                    "1.0.0-alpha.1",
                    "1.0.0-alpha",
                    "2.10.0",
                    "2.9.0",
                ]
            ),
            [
                "1.0.0-alpha",
                "1.0.0-alpha.1",
                "1.0.0-alpha.beta",
                "1.0.0-beta",
                "1.0.0-beta.2",
                "1.0.0-beta.11",
                "1.0.0-rc.1",
                "1.0.0",
                "2.9.0",
                "2.10.0",
            ]
        );
        assert_eq!(
            VersionAlgorithm::Semver.compare("1.0.0+build.1", "1.0.0"),
            Some(Ordering::Equal),
            "build metadata does not count in precedence"
        );
        assert_eq!(VersionAlgorithm::Semver.compare("01.0.0", "1.0.0"), None);
    }

    #[test]
    fn integer_orders_numerically() {
        assert_eq!(
            sorted(VersionAlgorithm::Integer, &["10", "9", "100", "1"]),
            ["1", "9", "10", "100"]
        );
    }

    #[test]
    fn alpha_ignores_case_and_accents() {
        assert_eq!(
            VersionAlgorithm::Alpha.compare("Édition", "edition"),
            Some(Ordering::Equal)
        );
        assert_eq!(
            sorted(VersionAlgorithm::Alpha, &["Beta", "alpha", "gamma"]),
            ["alpha", "Beta", "gamma"]
        );
    }

    #[test]
    fn date_orders_partial_dates_with_or_without_separators() {
        assert_eq!(
            sorted(
                VersionAlgorithm::Date,
                &[
                    "2024-03-01",
                    "20231231",
                    "2024",
                    "2024-02",
                    "2024-03-01T10:00:00Z"
                ]
            ),
            [
                "20231231",
                "2024",
                "2024-02",
                "2024-03-01",
                "2024-03-01T10:00:00Z"
            ]
        );
        assert_eq!(VersionAlgorithm::Date.compare("v1", "2024"), None);
    }

    #[test]
    fn natural_orders_numbers_by_value() {
        assert_eq!(
            sorted(
                VersionAlgorithm::Natural,
                &[
                    "Picture10",
                    "Picture2",
                    "Picture1",
                    "Picture 3",
                    "2.10",
                    "2.9"
                ]
            ),
            [
                "2.9",
                "2.10",
                "Picture 3",
                "Picture1",
                "Picture2",
                "Picture10"
            ]
        );
        assert_eq!(
            VersionAlgorithm::Natural.compare("v01", "v1"),
            Some(Ordering::Greater),
            "leading zeroes break a tie only"
        );
    }

    #[test]
    fn major_minor_orders_both_parts_numerically() {
        assert_eq!(
            sorted(
                VersionAlgorithm::MajorMinor,
                &["2.10", "2.9", "10.0", "1.99"]
            ),
            ["1.99", "2.9", "2.10", "10.0"]
        );
        assert_eq!(VersionAlgorithm::MajorMinor.compare("1.0.0", "1.0"), None);
    }

    #[test]
    fn sct_url_orders_one_edition_by_release_date() {
        let international = "http://snomed.info/sct/900000000000207008/version/";
        assert_eq!(
            VersionAlgorithm::SctUrl.compare(
                &format!("{international}20240101"),
                &format!("{international}20230701")
            ),
            Some(Ordering::Greater)
        );
        assert_eq!(
            VersionAlgorithm::SctUrl.compare(
                &format!("{international}20240101"),
                "http://snomed.info/sct/11000146104/version/20240331"
            ),
            None,
            "two editions have no order between them"
        );
    }

    #[test]
    fn us_date_reads_month_day_year() {
        assert_eq!(
            sorted(
                VersionAlgorithm::UsDate,
                &["12312023", "01022024", "6/1/2023"]
            ),
            ["6/1/2023", "12312023", "01022024"]
        );
    }

    fn candidate<'a>(
        version: &'a str,
        status: &'a str,
        algorithm: Option<VersionAlgorithm>,
    ) -> Candidate<'a> {
        Candidate {
            version,
            status: Some(status),
            algorithm,
        }
    }

    #[test]
    fn with_no_algorithm_2_10_is_later_than_2_9() {
        let candidates = [
            candidate("2.9", "active", None),
            candidate("2.10", "active", None),
        ];
        assert_eq!(latest(&candidates), Some(1));
    }

    // "The correct version to use is the latest version approved for production
    // use" (<https://hl7.org/fhir/R5/references.html#versions>).
    #[test]
    fn an_active_version_is_chosen_over_a_later_draft() {
        let candidates = [
            candidate("2.0.0", "draft", Some(VersionAlgorithm::Semver)),
            candidate("1.0.0", "active", Some(VersionAlgorithm::Semver)),
            candidate("3.0.0", "retired", Some(VersionAlgorithm::Semver)),
        ];
        assert_eq!(latest(&candidates), Some(1));
        let drafts = [
            candidate("1.0.0", "draft", Some(VersionAlgorithm::Semver)),
            candidate("2.0.0", "draft", Some(VersionAlgorithm::Semver)),
        ];
        assert_eq!(
            latest(&drafts),
            Some(1),
            "with no active version, the latest"
        );
    }

    #[test]
    fn the_declared_algorithm_decides_where_the_fallback_would_not() {
        let candidates = [
            candidate("06012024", "active", Some(VersionAlgorithm::UsDate)),
            candidate("12012023", "active", Some(VersionAlgorithm::UsDate)),
        ];
        assert_eq!(latest(&candidates), Some(0));
        assert_eq!(
            latest(&[
                candidate("06012024", "active", None),
                candidate("12012023", "active", None)
            ]),
            Some(1),
            "the fallback reads the digits as one number"
        );
    }

    // "If no version or edition is specified, the terminology service SHALL use
    // the latest version available for its default edition (or the International
    // Edition, if no other edition is the default)" (THO SNOMEDCT.html).
    #[test]
    fn sct_url_prefers_the_international_edition() {
        let candidates = [
            candidate(
                "http://snomed.info/sct/11000146104/version/20250331",
                "active",
                Some(VersionAlgorithm::SctUrl),
            ),
            candidate(
                "http://snomed.info/sct/900000000000207008/version/20240101",
                "active",
                Some(VersionAlgorithm::SctUrl),
            ),
            candidate(
                "http://snomed.info/sct/900000000000207008/version/20250101",
                "active",
                Some(VersionAlgorithm::SctUrl),
            ),
        ];
        assert_eq!(latest(&candidates), Some(2));
        let undeclared = candidates.map(|candidate| Candidate {
            algorithm: None,
            ..candidate
        });
        assert_eq!(
            latest(&undeclared),
            Some(2),
            "version URIs with no algorithm declared are read as sct-url"
        );
    }

    #[test]
    fn a_version_of_the_declared_form_outranks_one_that_is_not() {
        let candidates = [
            candidate("1.0.0", "active", Some(VersionAlgorithm::Semver)),
            candidate("next", "active", Some(VersionAlgorithm::Semver)),
        ];
        assert_eq!(latest(&candidates), Some(0));
        assert_eq!(latest(&[]), None);
    }
}
