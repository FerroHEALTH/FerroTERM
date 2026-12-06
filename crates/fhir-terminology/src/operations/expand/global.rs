// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The global language packs an expansion reports as `used-supplement`.

use crate::compose::UsedVersion;
use crate::operations::OperationError;
use crate::operations::sources::Sources;
use crate::supplement::Supplement;
use crate::valueset::expansion::Contains;

/// Adds to `used` each global supplement of a system version the expansion
/// drew on that contributed to `contains`.
///
/// "A server SHALL report a global language pack as a `used-supplement` in
/// `$lookup` and `$expand` when it contributes a display or a designation"
/// (<https://hl7.org/fhir/uv/tx-ecosystem/requirements.html>, `CodeSystem`
/// supplements). Test cases 1.12.0 count a pack whose designation the text
/// `filter` matched as contributing, since it decided what the expansion
/// contains (`search-lang-supplement-only`).
///
/// # Errors
///
/// Returns [`OperationError`] when a system version the expansion used no
/// longer resolves.
pub(super) fn report(
    sources: &Sources<'_>,
    versions: &[UsedVersion],
    language: Option<&str>,
    filter: Option<&str>,
    contains: &[Contains],
    used: &mut Vec<String>,
) -> Result<(), OperationError> {
    let words = filter.map(designation_index::tokenize::prefixes);
    for version in versions {
        let globals = sources
            .registry
            .global_supplements(&version.url, &version.version);
        if globals.is_empty() {
            continue;
        }
        let searched = match language {
            Some(language) => Some(language.to_owned()),
            None => sources
                .registry
                .resolve(&version.url, Some(&version.version))?
                .provider
                .language()
                .map(str::to_owned),
        };
        for global in globals {
            let canonical = global.canonical();
            let matched = words.as_deref().is_some_and(|words| {
                matches(global, &version.url, words, searched.as_deref(), contains)
            });
            if !used.contains(&canonical)
                && (matched || contributes(global, &version.url, language, contains))
            {
                used.push(canonical);
            }
        }
    }
    Ok(())
}

/// Whether `supplement` gave an entry of `system` in `contains`, at any depth,
/// its display or a designation.
fn contributes(
    supplement: &Supplement,
    system: &str,
    language: Option<&str>,
    contains: &[Contains],
) -> bool {
    contains.iter().any(|entry| {
        (entry.system == system
            && supplement.contributes(
                &entry.code,
                entry.display.as_deref(),
                language,
                &entry.designations,
            ))
            || contributes(supplement, system, language, &entry.contains)
    })
}

/// Whether a designation `supplement` gives an entry of `system` in
/// `contains`, at any depth, matches the text filter's `words`.
fn matches(
    supplement: &Supplement,
    system: &str,
    words: &[String],
    searched: Option<&str>,
    contains: &[Contains],
) -> bool {
    contains.iter().any(|entry| {
        (entry.system == system && supplement.matches_text(&entry.code, words, searched))
            || matches(supplement, system, words, searched, &entry.contains)
    })
}
