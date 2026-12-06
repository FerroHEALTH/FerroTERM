// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! BCP 13 media types (`urn:ietf:bcp:13`): the grammar of RFC 6838 §4.2 and
//! RFC 2045 §5.1 over the IANA Media Types registry.
//!
//! A media type is a code when it parses; `registered` says whether its
//! `type/subtype` is in the registry. Parameters narrow a type, so
//! `application/fhir+json` subsumes `application/fhir+json; fhirversion=4.0`,
//! and a parameter at the default its RFC defines is the bare type itself. The system cannot be
//! enumerated, only the registered types can.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use concept_graph::subsumption::Outcome;

use super::grammar::{Grammar, GrammarProvider, Table, outcome};
use super::interned::Interned;
use crate::provider::declaration::{
    Compositional, ContentMode, Declaration, FilterDefinition, PropertyDefinition, PropertyKind,
};
use crate::provider::filter::{Filter, FilterOperator};
use crate::provider::{
    Concept, ConceptSet, Identity, Property, PropertyValue, Status, error::ProviderError,
};

/// The system URI (<https://hl7.org/fhir/R4B/terminologies-systems.html>).
pub const URL: &str = "urn:ietf:bcp:13";

/// The vendored registry, one CSV per top-level type.
const REGISTRY_CSV: [(&str, &str); 10] = [
    (
        "application",
        include_str!("../../data/iana/media-types/application.csv"),
    ),
    (
        "audio",
        include_str!("../../data/iana/media-types/audio.csv"),
    ),
    ("font", include_str!("../../data/iana/media-types/font.csv")),
    (
        "haptics",
        include_str!("../../data/iana/media-types/haptics.csv"),
    ),
    (
        "image",
        include_str!("../../data/iana/media-types/image.csv"),
    ),
    (
        "message",
        include_str!("../../data/iana/media-types/message.csv"),
    ),
    (
        "model",
        include_str!("../../data/iana/media-types/model.csv"),
    ),
    (
        "multipart",
        include_str!("../../data/iana/media-types/multipart.csv"),
    ),
    ("text", include_str!("../../data/iana/media-types/text.csv")),
    (
        "video",
        include_str!("../../data/iana/media-types/video.csv"),
    ),
];

/// The parameters whose meaning the server knows, so a difference in them
/// decides subsumption; a difference in any other parameter cannot be
/// decided. No specification lists these: our own design.
const KNOWN_PARAMETERS: [&str; 10] = [
    "boundary",
    "charset",
    "codecs",
    "delsp",
    "fhirversion",
    "format",
    "level",
    "profile",
    "type",
    "version",
];

/// The parameter defaults the defining RFCs give, by `type/subtype`: a bare
/// type already carries them, so writing one out names the same type.
///
/// `text/plain` keeps US-ASCII as its default charset (RFC 6657 §4, after RFC
/// 2046 §4.1.2) and `Fixed` as its default format (RFC 3676 §4).
const DEFAULTS: [(&str, &str, &str); 2] = [
    ("text/plain", "charset", "us-ascii"),
    ("text/plain", "format", "fixed"),
];

/// The registered `type/subtype` values, lower case, sorted.
static REGISTERED: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut out = BTreeSet::new();
    for (_, text) in REGISTRY_CSV {
        let mut reader = csv::ReaderBuilder::new()
            .flexible(true)
            .from_reader(text.as_bytes());
        for record in reader.records().flatten() {
            if let Some(template) = record.get(1)
                && let Some(parsed) = parse(template)
            {
                out.insert(parsed.base());
            }
        }
    }
    out.into_iter().collect()
});

/// A parsed media type, lower case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaType {
    /// The top-level type.
    pub kind: String,
    /// The subtype, suffix included.
    pub subtype: String,
    /// The parameters in the order given, names and values lower case.
    pub parameters: Vec<(String, String)>,
}

impl MediaType {
    /// `type/subtype`.
    #[must_use]
    pub fn base(&self) -> String {
        format!("{}/{}", self.kind, self.subtype)
    }

    /// `type/subtype; name=value; …`, the parameters sorted by name and a
    /// value that is no token quoted.
    // NOTE: tx-ecosystem IG test cases 1.12.0 (54ae123), mimetype-cs-validate-quoted-semicolon: the
    // normal form of `text/plain; z="a;b=c"; a=1` is `text/plain; a=1; z="a;b=c"`.
    #[must_use]
    pub fn canonical(&self) -> String {
        let mut parameters: Vec<&(String, String)> = self.parameters.iter().collect();
        parameters.sort_by(|a, b| a.0.cmp(&b.0));
        let mut text = self.base();
        for (name, value) in parameters {
            text.push_str("; ");
            text.push_str(name);
            text.push('=');
            text.push_str(&written(value));
        }
        text
    }

    /// The parameters, with the RFC defaults of [`DEFAULTS`] filled in where
    /// the type leaves them out.
    fn parameter_map(&self) -> BTreeMap<&str, &str> {
        let mut map: BTreeMap<&str, &str> = self
            .parameters
            .iter()
            .map(|(n, v)| (n.as_str(), v.as_str()))
            .collect();
        let base = self.base();
        for (media, name, value) in DEFAULTS {
            if media == base {
                map.entry(name).or_insert(value);
            }
        }
        map
    }
}

/// A restricted name (RFC 6838 §4.2): a letter or digit, then up to 126 of
/// `[A-Za-z0-9!#$&^_.+-]`.
fn is_restricted_name(s: &str) -> bool {
    let bytes = s.as_bytes();
    let Some(first) = bytes.first() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && bytes.len() <= 127
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$&^_.+-".contains(b))
}

/// An RFC 2045 token: no space, control, or tspecial characters.
fn is_token(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b > 0x20 && b < 0x7f && !b"()<>@,;:\\\"/[]?=".contains(&b))
}

/// Parses `text` as a media type with parameters.
// NOTE: RFC 9110 §5.6.4 and §8.3.1: a parameter value is a token or a quoted-string, and a `;`
// or `=` inside the quotes is part of the value, so the split follows the quotes.
#[must_use]
pub fn parse(text: &str) -> Option<MediaType> {
    let (base, mut rest) = text.split_once(';').map_or((text, ""), |(b, r)| (b, r));
    let base = base.trim();
    let (kind, subtype) = base.split_once('/')?;
    if !is_restricted_name(kind) || !is_restricted_name(subtype) {
        return None;
    }
    let mut parameters = Vec::new();
    let mut more = text.contains(';');
    while more {
        let (name, after) = rest.split_once('=')?;
        let name = name.trim();
        if !is_token(name) {
            return None;
        }
        let after = after.trim_start();
        let (value, tail) = if let Some(quoted) = after.strip_prefix('"') {
            quoted_string(quoted)?
        } else {
            let end = after.find(';').unwrap_or(after.len());
            let (token, tail) = after.split_at(end);
            let token = token.trim_end();
            if !is_token(token) {
                return None;
            }
            (token.to_owned(), tail)
        };
        let tail = tail.trim_start();
        match tail.strip_prefix(';') {
            Some(next) => rest = next,
            None if tail.is_empty() => more = false,
            None => return None,
        }
        parameters.push((name.to_ascii_lowercase(), value.to_ascii_lowercase()));
    }
    Some(MediaType {
        kind: kind.to_ascii_lowercase(),
        subtype: subtype.to_ascii_lowercase(),
        parameters,
    })
}

/// The value of a quoted-string whose opening `"` is already read, and the
/// text after its closing `"`; `None` when it never closes or holds a
/// character RFC 9110 §5.6.4 leaves out.
fn quoted_string(text: &str) -> Option<(String, &str)> {
    let mut value = String::new();
    let mut chars = text.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Some((value, text.get(at + 1..)?)),
            '\\' => value.push(chars.next().map(|(_, escaped)| escaped)?),
            '\t' | ' '..='~' => value.push(c),
            c if u32::from(c) >= 0x80 => value.push(c),
            _ => return None,
        }
    }
    None
}

/// `value` as it is written in a normal form: a token as it is, anything
/// else as a quoted-string with `"` and `\` escaped (RFC 9110 §5.6.4).
fn written(value: &str) -> String {
    if is_token(value) {
        return value.to_owned();
    }
    let mut out = String::from('"');
    for c in value.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// The BCP 13 grammar: RFC 6838 media types over the IANA registry.
#[derive(Debug)]
pub struct MediaTypes {
    registered: u32,
}

/// The BCP 13 provider.
pub type Bcp13Provider = GrammarProvider<MediaTypes>;

impl Default for Bcp13Provider {
    fn default() -> Self {
        Self::new()
    }
}

impl Bcp13Provider {
    /// The provider over the vendored registry; the registered types take
    /// the first ordinals so `registered = true` enumerates.
    #[must_use]
    pub fn new() -> Self {
        let interned = Interned::default();
        for base in REGISTERED.iter() {
            // NOTE: the table starts empty and holds fewer than u32::MAX entries, so
            // interning the registry cannot fail; a failure would be a defect.
            if interned.intern(base).is_err() {
                break;
            }
        }
        let registered = u32::try_from(interned.len()).unwrap_or(u32::MAX);
        let filter =
            |code: &str, description: &str, operators: Vec<FilterOperator>| FilterDefinition {
                code: code.to_owned(),
                description: Some(description.to_owned()),
                operators,
                value: String::from("a value"),
            };
        GrammarProvider::from_parts(
            Identity {
                url: URL.to_owned(),
                version: String::new(),
                title: Some(String::from("IETF BCP 13 media types")),
                name: None,
                version_needed: false,
            },
            Declaration {
                expansion_properties: Vec::new(),
                content: ContentMode::NotPresent,
                case_sensitive: false,
                hierarchy_meaning: None,
                // NOTE: RFC 6838 §4.2 defines the `type/subtype` construction
                // with parameters, and this provider parses it, so the grammar
                // is both defined and supported.
                compositional: Compositional::Supported,
                // NOTE: a media type is a protocol identifier that RFC 6838
                // registers under one spelling and never translates, and this
                // system's display is that spelling, so it states no language.
                languages: Vec::new(),
                properties: vec![
                    PropertyDefinition {
                        code: String::from("base"),
                        uri: None,
                        description: Some(String::from("The type, and the type/subtype")),
                        kind: PropertyKind::Code,
                    },
                    PropertyDefinition {
                        code: String::from("registered"),
                        uri: None,
                        description: Some(String::from(
                            "Whether type/subtype is registered with IANA",
                        )),
                        kind: PropertyKind::Boolean,
                    },
                ],
                filters: vec![
                    filter(
                        "base",
                        "Media types of this type, or of this type/subtype",
                        vec![FilterOperator::Equal, FilterOperator::In],
                    ),
                    filter(
                        "registered",
                        "Registered (true) or unregistered (false) types; only `true` enumerates",
                        vec![FilterOperator::Equal],
                    ),
                ],
                capabilities: BTreeSet::new(),
                implicit_forms: Vec::new(),
            },
            interned,
            MediaTypes { registered },
        )
    }
}

impl MediaTypes {
    fn media_type(table: &Table<'_>, concept: Concept) -> Option<MediaType> {
        table.code(concept).and_then(|code| parse(&code))
    }

    fn is_registered(media: &MediaType) -> bool {
        REGISTERED.binary_search(&media.base()).is_ok()
    }

    fn matches(media: &MediaType, filter: &Filter) -> Result<bool, ProviderError> {
        let unsupported = || ProviderError::UnsupportedFilter {
            property: filter.property.clone(),
            operator: filter.op.code().to_owned(),
        };
        match (filter.property.as_str(), filter.op) {
            ("base", FilterOperator::Equal) => {
                let wanted = filter.value.trim().to_ascii_lowercase();
                Ok(media.kind == wanted || media.base() == wanted)
            }
            ("base", FilterOperator::In) => Ok(filter.value.split(',').any(|w| {
                let wanted = w.trim().to_ascii_lowercase();
                media.kind == wanted || media.base() == wanted
            })),
            ("registered", FilterOperator::Equal) => {
                let wanted = match filter.value.trim() {
                    "true" => true,
                    "false" => false,
                    other => {
                        return Err(ProviderError::invalid_filter_value(
                            &filter.property,
                            other,
                            "`true` or `false`",
                        ));
                    }
                };
                Ok(Self::is_registered(media) == wanted)
            }
            _ => Err(unsupported()),
        }
    }
}

impl Grammar for MediaTypes {
    fn canonical(&self, code: &str) -> Option<String> {
        parse(code).map(|media| media.canonical())
    }

    fn display(
        &self,
        table: &Table<'_>,
        concept: Concept,
    ) -> Result<Option<String>, ProviderError> {
        Ok(table.code(concept))
    }

    fn status(&self, _table: &Table<'_>, _concept: Concept) -> Result<Status, ProviderError> {
        Ok(Status {
            standards_status: None,
            active: true,
            inactive_reason: None,
            noted_status: None,
            abstract_concept: false,
        })
    }

    fn properties(
        &self,
        table: &Table<'_>,
        concept: Concept,
    ) -> Result<Vec<Property>, ProviderError> {
        let Some(media) = Self::media_type(table, concept) else {
            return Ok(Vec::new());
        };
        Ok(vec![
            Property {
                code: String::from("base"),
                value: Some(PropertyValue::Code(media.kind.clone())),
                ..Property::default()
            },
            Property {
                code: String::from("base"),
                value: Some(PropertyValue::Code(media.base())),
                ..Property::default()
            },
            Property {
                code: String::from("registered"),
                value: Some(PropertyValue::Boolean(Self::is_registered(&media))),
                ..Property::default()
            },
        ])
    }

    fn filter_all(
        &self,
        table: &Table<'_>,
        filters: &[Filter],
    ) -> Result<ConceptSet, ProviderError> {
        let bounded = filters.iter().any(|f| {
            f.property == "registered" && f.op == FilterOperator::Equal && f.value.trim() == "true"
        });
        if !bounded {
            for filter in filters {
                table.declared(filter)?;
            }
            return Err(ProviderError::NotEnumerable);
        }
        let mut set = ConceptSet::new();
        for index in 0..self.registered {
            let concept = Concept::new(index);
            let Some(media) = Self::media_type(table, concept) else {
                continue;
            };
            let mut keep = true;
            for filter in filters {
                if !Self::matches(&media, filter)? {
                    keep = false;
                    break;
                }
            }
            if keep {
                set.insert(index);
            }
        }
        Ok(set)
    }

    fn filter_matches(
        &self,
        table: &Table<'_>,
        concept: Concept,
        filter: &Filter,
    ) -> Result<bool, ProviderError> {
        let Some(media) = Self::media_type(table, concept) else {
            return Ok(false);
        };
        Self::matches(&media, filter)
    }

    /// Parameters narrow a media type: `a` subsumes `b` when `a`'s parameters
    /// are among `b`'s with the same values. A difference in a parameter the
    /// server does not know cannot be decided.
    fn subsumes(
        &self,
        table: &Table<'_>,
        a: Concept,
        b: Concept,
    ) -> Result<Option<Outcome>, ProviderError> {
        let (Some(a), Some(b)) = (Self::media_type(table, a), Self::media_type(table, b)) else {
            return Ok(None);
        };
        if a.base() != b.base() {
            return Ok(Some(Outcome::NotSubsumed));
        }
        let pa = a.parameter_map();
        let pb = b.parameter_map();
        let differing: Vec<&str> = pa
            .iter()
            .filter(|(n, v)| pb.get(*n) != Some(v))
            .map(|(n, _)| *n)
            .chain(
                pb.iter()
                    .filter(|(n, v)| pa.get(*n) != Some(v))
                    .map(|(n, _)| *n),
            )
            .collect();
        if let Some(unknown) = differing.iter().find(|n| !KNOWN_PARAMETERS.contains(n)) {
            return Err(ProviderError::CannotDetermine(format!(
                "the parameter `{unknown}` of `{}` is not one the server knows the meaning of",
                a.base()
            )));
        }
        // NOTE: RFC 6657 §3 leaves a `text/*` type with no stated charset rule defaulting
        // to US-ASCII or to none, so its absence is not a value the server can compare
        // (ecosystem IG at `9c2bbce`, `requirements.md`, BCP 13: "SHALL return an error rather than guessing").
        if a.kind == "text"
            && differing.contains(&"charset")
            && !DEFAULTS
                .iter()
                .any(|(media, name, _)| *media == a.base() && *name == "charset")
            && (!pa.contains_key("charset") || !pb.contains_key("charset"))
        {
            return Err(ProviderError::CannotDetermine(format!(
                "the default charset of `{}` is not stated, so a charset cannot be compared with its absence",
                a.base()
            )));
        }
        let a_in_b = pa.iter().all(|(n, v)| pb.get(n) == Some(v));
        let b_in_a = pb.iter().all(|(n, v)| pa.get(n) == Some(v));
        Ok(Some(outcome(a_in_b, b_in_a)))
    }
}
