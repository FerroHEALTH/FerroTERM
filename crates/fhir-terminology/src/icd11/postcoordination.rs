// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The postcoordination expressions of an ICD-11 linearization: each
//! qualifier bound to an axis of the code it qualifies, the normal form, and
//! the display, code and properties of the validated expression.
//!
//! The contract is the HL7 terminology ecosystem IG's ICD-11 page
//! (`HL7/fhir-tx-ecosystem-ig` at `9c2bbce`, `input/pagecontent/icd-11.md`,
//! Post Coordination Expressions and Properties). The axis a code binds to is
//! the suite's rule (`tests/icd-11/doco.txt` at `9c2bbce`, items 12b and "How
//! an expression is read"): an axis with no value first, a required one
//! before WHO's order, the codes taken in entity id order.

use std::sync::PoisonError;

use ::icd11::expression::{Expression, Group as Written};
use ::icd11::{Linearization, SCHEMA};
use concept_graph::ordinal::Ordinal;

use crate::provider::{
    CodeSystemProvider, Concept, Located, Property, PropertyValue,
    error::ProviderError,
    subproperty::{LeafSubproperty, NestedSubproperty, Subproperty},
};

use super::{Icd11Provider, Scale, axis_short};

/// The `allowMultipleValues` of an axis that takes one value.
const NOT_ALLOWED: &str = "NotAllowed";

/// One code with its qualifiers bound to its axes, in normal order.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Group {
    code: u32,
    qualifiers: Vec<Bound>,
}

/// A code on an axis of the code it qualifies, the axis an index into that
/// code's scales; a `/` member on no axis of the root has none.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Bound {
    axis: Option<usize>,
    group: Group,
}

/// A validated postcoordination expression.
#[derive(Debug, Clone)]
pub(super) struct Cluster {
    /// The root with its `&` qualifiers.
    root: Group,
    /// The `/` members, bound to the root's axes.
    members: Vec<Bound>,
    /// Whether the qualifiers are written with ICF's `.`.
    dotted: bool,
}

impl Icd11Provider {
    /// Whether `value` is on the scale: one of its entities or under one.
    fn fits(&self, scale: &Scale, value: u32) -> bool {
        scale.entities.iter().any(|&e| {
            e == value
                || self
                    .stored()
                    .tree
                    .graph
                    .closure
                    .is_ancestor(Ordinal::new(e), Ordinal::new(value))
        })
    }

    /// The axis of `code` that `value` binds to, given the axes already
    /// carrying a value: an axis with none first, a required one before
    /// WHO's order.
    fn bind(&self, code: u32, value: u32, filled: &[usize]) -> Option<usize> {
        let scales = self.system().scales.get(&code)?;
        let candidates: Vec<(usize, &Scale)> = scales
            .iter()
            .enumerate()
            .filter(|(_, scale)| self.fits(scale, value))
            .collect();
        let first = |open: bool, required: bool| {
            candidates
                .iter()
                .find(|(axis, scale)| {
                    (!open || !filled.contains(axis)) && (!required || scale.required)
                })
                .map(|(axis, _)| *axis)
        };
        first(true, true)
            .or_else(|| first(true, false))
            .or_else(|| first(false, true))
            .or_else(|| first(false, false))
    }

    /// The entity id of a group and the group in entity ids: the order a
    /// group sorts in after its axis, so the same member with other
    /// qualifiers stays apart.
    fn sort_key(&self, group: &Group) -> (String, String) {
        (
            self.code_of(group.code),
            spell_group(group, '&', &|o| Some(self.code_of(o))).unwrap_or_default(),
        )
    }

    /// Binds each of `values` to an axis of `code` in entity id order, the
    /// axes in `filled` already carrying a value, then puts them in the
    /// normal order; a duplicate is deleted and a value on no axis has none.
    fn bind_all(&self, code: u32, mut values: Vec<Group>, mut filled: Vec<usize>) -> Vec<Bound> {
        values.sort_by_cached_key(|group| self.sort_key(group));
        values.dedup();
        let mut bound = Vec::with_capacity(values.len());
        for group in values {
            let axis = self.bind(code, group.code, &filled);
            filled.extend(axis);
            bound.push(Bound { axis, group });
        }
        bound.sort_by_cached_key(|b| (b.axis.unwrap_or(usize::MAX), self.sort_key(&b.group)));
        bound
    }

    /// One written code and its qualifiers, resolved, with each qualifier
    /// bound to an axis of the code; `None` when the code, or an ICF dotted
    /// qualifier, names no concept.
    fn group(
        &self,
        text: &str,
        written: &Written,
        dotted: bool,
    ) -> Result<Option<Group>, ProviderError> {
        let invalid = |reason: String| ProviderError::InvalidCode {
            code: text.to_owned(),
            reason,
        };
        let Some(code) = self.resolve(&written.code)? else {
            return Ok(None);
        };
        let mut values = Vec::with_capacity(written.qualifiers.len());
        for token in &written.qualifiers {
            let Some(value) = self.resolve(token)? else {
                // NOTE: an ICF dotted qualifier that is no code (`d5409.3`) is an unknown
                // code (the ecosystem's `lookup-icf-pc-old`), not a malformed expression.
                if dotted {
                    return Ok(None);
                }
                return Err(invalid(format!("`{token}` is not a code")));
            };
            values.push(value);
        }
        let single = |&value: &u32| Group {
            code: value,
            qualifiers: Vec::new(),
        };
        let qualifiers = self.bind_all(code, values.iter().map(single).collect(), Vec::new());
        if let Some(stray) = qualifiers.iter().find(|bound| bound.axis.is_none()) {
            let token = values
                .iter()
                .position(|&value| value == stray.group.code)
                .and_then(|at| written.qualifiers.get(at))
                .map_or("", String::as_str);
            return Err(invalid(format!(
                "`{token}` is on no postcoordination axis of `{}`",
                written.code
            )));
        }
        Ok(Some(Group { code, qualifiers }))
    }

    /// Validates the expression `text`, interning its normal form when it holds.
    pub(super) fn cluster(
        &self,
        text: &str,
        expression: &Expression,
    ) -> Result<Option<Located>, ProviderError> {
        let Some(root) = self.group(text, &expression.root, expression.dotted)? else {
            return Ok(None);
        };
        let mut members = Vec::with_capacity(expression.members.len());
        for member in &expression.members {
            let Some(group) = self.group(text, member, expression.dotted)? else {
                return Ok(None);
            };
            members.push(group);
        }
        let filled = root.qualifiers.iter().filter_map(|b| b.axis).collect();
        let members = self.bind_all(root.code, members, filled);
        let cluster = Cluster {
            root,
            members,
            dotted: expression.dotted,
        };
        let code = self.cluster_code(&cluster);
        let index = self.system().expressions.intern(&code)?.index();
        let mut clusters = self
            .system()
            .clusters
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(slot) = Self::at(index) {
            if slot == clusters.len() {
                clusters.push(cluster);
            } else if let Some(existing) = clusters.get_mut(slot) {
                *existing = cluster;
            }
        }
        Ok(Some(Located {
            concept: Concept::new(self.stored().concepts.saturating_add(index)),
            code,
        }))
    }

    pub(super) fn cluster_of(&self, concept: Concept) -> Option<Cluster> {
        let index = concept.index().checked_sub(self.stored().concepts)?;
        self.system()
            .clusters
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(Self::at(index)?)
            .cloned()
    }

    /// The display of an expression in its normal form, for a request that
    /// names it by no spelling of its own.
    pub(super) fn cluster_display(
        &self,
        cluster: &Cluster,
        language: Option<&str>,
    ) -> Result<String, ProviderError> {
        let group = |group: &Group| {
            (
                group.code,
                group.qualifiers.iter().map(|b| b.group.code).collect(),
            )
        };
        let parts: Vec<(u32, Vec<u32>)> = std::iter::once(group(&cluster.root))
            .chain(cluster.members.iter().map(|member| group(&member.group)))
            .collect();
        self.render(&parts, language)
    }

    /// The display of an expression as `spelling` writes it, duplicates kept
    /// (`icd-11.md`, Display Terms); `None` when a code of it names no
    /// concept.
    pub(super) fn written_display(
        &self,
        expression: &Expression,
        language: Option<&str>,
    ) -> Result<Option<String>, ProviderError> {
        let mut parts = Vec::with_capacity(expression.members.len().saturating_add(1));
        for written in std::iter::once(&expression.root).chain(&expression.members) {
            let Some(code) = self.resolve(&written.code)? else {
                return Ok(None);
            };
            let mut qualifiers = Vec::with_capacity(written.qualifiers.len());
            for token in &written.qualifiers {
                let Some(value) = self.resolve(token)? else {
                    return Ok(None);
                };
                qualifiers.push(value);
            }
            parts.push((code, qualifiers));
        }
        self.render(&parts, language).map(Some)
    }

    /// Each code's title with its qualifiers' titles in brackets, the members
    /// joined by ` / `.
    fn render(
        &self,
        parts: &[(u32, Vec<u32>)],
        language: Option<&str>,
    ) -> Result<String, ProviderError> {
        let mut out = Vec::with_capacity(parts.len());
        for (code, qualifiers) in parts {
            let mut part = self.title(*code, language)?.unwrap_or_default();
            for &qualifier in qualifiers {
                part.push_str(" [");
                part.push_str(&self.title(qualifier, language)?.unwrap_or_default());
                part.push(']');
            }
            out.push(part);
        }
        Ok(out.join(" / "))
    }

    /// The normal form of an expression, in entity ids.
    fn cluster_code(&self, cluster: &Cluster) -> String {
        spell(cluster, &|ordinal| Some(self.code_of(ordinal))).unwrap_or_default()
    }

    /// The normal form in short codes, when every code has one.
    pub(super) fn cluster_classification_code(&self, cluster: &Cluster) -> Option<String> {
        spell(cluster, &|ordinal| self.classification_code(ordinal))
    }

    /// A code of this system as a `Coding`, with its title.
    fn coding(&self, ordinal: u32, language: Option<&str>) -> Result<PropertyValue, ProviderError> {
        Ok(PropertyValue::Coding {
            system: self.identity().url.clone(),
            code: self.code_of(ordinal),
            display: self.title(ordinal, language)?,
        })
    }

    /// The `value` subproperties of `bounds`, each `/` member's own
    /// `postcoordination` under it, with every axis's metadata when `metadata`.
    fn values<'a>(
        &self,
        bounds: impl Iterator<Item = &'a Bound>,
        language: Option<&str>,
        metadata: bool,
    ) -> Result<Vec<Subproperty>, ProviderError> {
        bounds
            .map(|bound| {
                Ok(Subproperty {
                    code: String::from("value"),
                    value: self.coding(bound.group.code, language)?,
                    description: None,
                    subproperties: self.own_postcoordination(&bound.group, language, metadata)?,
                })
            })
            .collect()
    }

    /// A `/` member's own `postcoordination`, one level down inside its
    /// `value`, as the root's is listed: by default one part per axis of the
    /// member that has a value, with its `axis` and `value`s; with `metadata`
    /// every axis of the member, valued or not, with `allowMultipleValues`,
    /// `axis`, `required`, its `value`s and `valueSet`; then one part with the
    /// `value`s on no axis of the member (`icd-11.md`, Properties).
    fn own_postcoordination(
        &self,
        member: &Group,
        language: Option<&str>,
        metadata: bool,
    ) -> Result<Vec<NestedSubproperty>, ProviderError> {
        let on = |axis: Option<usize>| {
            member
                .qualifiers
                .iter()
                .filter(move |bound| bound.axis == axis)
        };
        let values = |axis: Option<usize>| {
            on(axis)
                .map(|bound| {
                    Ok(LeafSubproperty {
                        code: String::from("value"),
                        value: self.coding(bound.group.code, language)?,
                        description: None,
                    })
                })
                .collect::<Result<Vec<_>, ProviderError>>()
        };
        let part = |subproperties| NestedSubproperty {
            code: String::from("postcoordination"),
            value: None,
            description: None,
            subproperties,
        };
        let mut out = Vec::new();
        let scales = self.system().scales.get(&member.code);
        let leaf = |(code, value): (&str, PropertyValue)| LeafSubproperty {
            code: String::from(code),
            value,
            description: None,
        };
        for (index, scale) in scales.into_iter().flatten().enumerate() {
            if !metadata && on(Some(index)).next().is_none() {
                continue;
            }
            let mut subproperties = Vec::new();
            if metadata {
                subproperties.extend(axis_head(scale).into_iter().map(leaf));
            } else {
                subproperties.push(leaf(("axis", axis_coding(&scale.axis))));
            }
            subproperties.extend(values(Some(index))?);
            if metadata {
                subproperties.push(leaf(self.axis_value_set(member.code, scale)));
            }
            out.push(part(subproperties));
        }
        if on(None).next().is_some() {
            out.push(part(values(None)?));
        }
        Ok(out)
    }

    /// `code`, `classificationCode`, `stem`, and one `postcoordination`
    /// property per axis of the root that has a value, then one for the
    /// members on no axis of the root (`icd-11.md`, Properties).
    pub(super) fn cluster_properties(
        &self,
        cluster: &Cluster,
        language: Option<&str>,
    ) -> Result<Vec<Property>, ProviderError> {
        let mut out = vec![Property {
            code: String::from("code"),
            value: Some(PropertyValue::Code(self.cluster_code(cluster))),
            ..Property::default()
        }];
        if let Some(code) = self.cluster_classification_code(cluster) {
            out.push(Property {
                code: String::from("classificationCode"),
                value: Some(PropertyValue::Code(code)),
                ..Property::default()
            });
        }
        out.push(Property {
            code: String::from("stem"),
            value: Some(self.coding(cluster.root.code, language)?),
            ..Property::default()
        });
        let on_root = |axis: Option<usize>| {
            cluster
                .root
                .qualifiers
                .iter()
                .chain(&cluster.members)
                .filter(move |bound| bound.axis == axis)
        };
        let scales = self.system().scales.get(&cluster.root.code);
        for (index, scale) in scales.into_iter().flatten().enumerate() {
            if on_root(Some(index)).next().is_none() {
                continue;
            }
            let mut subproperties = vec![Subproperty {
                code: String::from("axis"),
                value: axis_coding(&scale.axis),
                description: None,
                subproperties: Vec::new(),
            }];
            subproperties.extend(self.values(on_root(Some(index)), language, false)?);
            out.push(Property {
                code: String::from("postcoordination"),
                subproperties,
                ..Property::default()
            });
        }
        if on_root(None).next().is_some() {
            out.push(Property {
                code: String::from("postcoordination"),
                subproperties: self.values(on_root(None), language, false)?,
                ..Property::default()
            });
        }
        Ok(out)
    }

    /// Every axis of `concept` (the root of an expression), valued or not,
    /// with `allowMultipleValues`, `axis`, `required`, its values and
    /// `valueSet`, then the members on no axis of the root; the answer to
    /// `post-coordination-metadata=true` (`icd-11.md`, Properties).
    pub(super) fn metadata_properties(
        &self,
        concept: Concept,
    ) -> Result<Vec<Property>, ProviderError> {
        let cluster = if concept.index() >= self.stored().concepts {
            match self.cluster_of(concept) {
                Some(cluster) => Some(cluster),
                None => return Ok(Vec::new()),
            }
        } else {
            None
        };
        let root = cluster.as_ref().map_or(concept.index(), |c| c.root.code);
        let bounds: Vec<&Bound> = cluster
            .iter()
            .flat_map(|c| c.root.qualifiers.iter().chain(&c.members))
            .collect();
        let mut out = Vec::new();
        let scales = self.system().scales.get(&root);
        for (index, scale) in scales.into_iter().flatten().enumerate() {
            let values = bounds.iter().copied().filter(|b| b.axis == Some(index));
            out.push(Property {
                code: String::from("postcoordination"),
                subproperties: self.axis_metadata(root, scale, values)?,
                ..Property::default()
            });
        }
        if bounds.iter().any(|b| b.axis.is_none()) {
            out.push(Property {
                code: String::from("postcoordination"),
                subproperties: self.values(
                    bounds.iter().copied().filter(|b| b.axis.is_none()),
                    None,
                    true,
                )?,
                ..Property::default()
            });
        }
        Ok(out)
    }

    /// One axis of `root` with its metadata: `allowMultipleValues`, `axis`,
    /// `required`, the `values` on it and `valueSet` (`icd-11.md`, Properties).
    fn axis_metadata<'a>(
        &self,
        root: u32,
        scale: &Scale,
        values: impl Iterator<Item = &'a Bound>,
    ) -> Result<Vec<Subproperty>, ProviderError> {
        let part = |(code, value): (&str, PropertyValue)| Subproperty {
            code: String::from(code),
            value,
            description: None,
            subproperties: Vec::new(),
        };
        let mut subproperties: Vec<Subproperty> = axis_head(scale).into_iter().map(part).collect();
        subproperties.extend(self.values(values, None, true)?);
        subproperties.push(part(self.axis_value_set(root, scale)));
        Ok(subproperties)
    }

    /// The `valueSet` part of an axis of `code`: the canonical of its
    /// postcoordination scale (`icd-11.md`, Properties).
    fn axis_value_set(&self, code: u32, scale: &Scale) -> (&'static str, PropertyValue) {
        (
            "valueSet",
            PropertyValue::String(format!(
                "{}/{}/postcoordinationScale/{}",
                self.identity().url,
                self.code_of(code),
                axis_short(&scale.axis)
            )),
        )
    }

    /// The axes that take one value and are given several, each a warning.
    // NOTE: tx-ecosystem `cs-validate-nf-axis-not-multiple` at 9c2bbce: several values on an
    // axis that takes one is still valid and in normal form, with a warning naming the axis.
    pub(super) fn cluster_advisories(&self, cluster: &Cluster) -> Vec<String> {
        let mut out = Vec::new();
        let root: Vec<&Bound> = cluster
            .root
            .qualifiers
            .iter()
            .chain(&cluster.members)
            .collect();
        self.crowded(cluster.root.code, &root, &mut out);
        for member in &cluster.members {
            let qualifiers: Vec<&Bound> = member.group.qualifiers.iter().collect();
            self.crowded(member.group.code, &qualifiers, &mut out);
        }
        out
    }

    /// One warning for each stem of `expression` with a required axis that
    /// no value fills, naming the stem as written with its own qualifiers.
    ///
    /// A `/` member fills an axis of the root only, so a member's axes are
    /// filled by its own qualifiers alone, and a member written twice is
    /// warned about once.
    // NOTE: `tests/icd-11/doco.txt` at 54ae123, "Still to write", decided 2026-11-17:
    // `requiredPostcoordination` means strongly encouraged, so an empty one is a warning.
    pub(super) fn required_advisories(
        &self,
        concept: Concept,
        text: &str,
    ) -> Result<Vec<String>, ProviderError> {
        let linearization = self.system().linearization;
        if linearization == Linearization::Foundation {
            return Ok(Vec::new());
        }
        let Some(expression) = Expression::parse(text.trim(), linearization == Linearization::Icf)
        else {
            return Ok(Vec::new());
        };
        if self
            .locate(text)?
            .is_none_or(|located| located.concept != concept)
        {
            return Ok(Vec::new());
        }
        let expression = &expression;
        let Some(root) = self.group(text, &expression.root, expression.dotted)? else {
            return Ok(Vec::new());
        };
        let mut members = Vec::with_capacity(expression.members.len());
        for written in &expression.members {
            let Some(group) = self.group(text, written, expression.dotted)? else {
                return Ok(Vec::new());
            };
            members.push((written, group));
        }
        let mut filled: Vec<usize> = root.qualifiers.iter().filter_map(|b| b.axis).collect();
        let bound = self.bind_all(
            root.code,
            members.iter().map(|(_, group)| group.clone()).collect(),
            filled.clone(),
        );
        filled.extend(bound.iter().filter_map(|b| b.axis));
        let qualifier = if expression.dotted { '.' } else { '&' };
        let mut out = Vec::new();
        self.empty_required(
            root.code,
            &filled,
            &stem(&expression.root, qualifier),
            &mut out,
        );
        let mut seen: Vec<&Group> = Vec::with_capacity(members.len());
        for (written, group) in &members {
            if seen.contains(&group) {
                continue;
            }
            seen.push(group);
            let own: Vec<usize> = group.qualifiers.iter().filter_map(|b| b.axis).collect();
            self.empty_required(group.code, &own, &stem(written, qualifier), &mut out);
        }
        Ok(out)
    }

    /// Pushes a warning for each required axis of `code` outside `filled`.
    fn empty_required(&self, code: u32, filled: &[usize], stem: &str, out: &mut Vec<String>) {
        let scales = self.system().scales.get(&code);
        for (index, scale) in scales.into_iter().flatten().enumerate() {
            if scale.required && !filled.contains(&index) {
                out.push(format!(
                    "The postcoordination axis '{}' of '{stem}' is required, and no value is given for it",
                    axis_short(&scale.axis)
                ));
            }
        }
    }

    /// Pushes a warning for each axis of `code` that takes one value and
    /// carries more than one of `bounds`.
    fn crowded(&self, code: u32, bounds: &[&Bound], out: &mut Vec<String>) {
        let scales = self.system().scales.get(&code);
        for (index, scale) in scales.into_iter().flatten().enumerate() {
            let count = bounds.iter().filter(|b| b.axis == Some(index)).count();
            if scale.multiple == NOT_ALLOWED && count > 1 {
                out.push(format!(
                    "The postcoordination axis '{}' of '{}' takes one value, and is given {count}",
                    axis_short(&scale.axis),
                    self.code_of(code)
                ));
            }
        }
    }
}

/// A written code with its qualifiers, as the request wrote them.
fn stem(written: &Written, qualifier: char) -> String {
    let mut text = written.code.clone();
    for token in &written.qualifiers {
        text.push(qualifier);
        text.push_str(token);
    }
    text
}

/// The normal form of `cluster` written with `name`, `None` when a code has
/// no name.
fn spell(cluster: &Cluster, name: &dyn Fn(u32) -> Option<String>) -> Option<String> {
    let qualifier = if cluster.dotted { '.' } else { '&' };
    let mut text = spell_group(&cluster.root, qualifier, name)?;
    for member in &cluster.members {
        text.push('/');
        text.push_str(&spell_group(&member.group, qualifier, name)?);
    }
    Some(text)
}

/// One group written with `name`, each qualifier after `qualifier`.
fn spell_group(
    group: &Group,
    qualifier: char,
    name: &dyn Fn(u32) -> Option<String>,
) -> Option<String> {
    let mut text = name(group.code)?;
    for bound in &group.qualifiers {
        text.push(qualifier);
        text.push_str(&name(bound.group.code)?);
    }
    Some(text)
}

/// The parts that open an axis's metadata: `allowMultipleValues`, `axis` and
/// `required` (`icd-11.md`, Properties).
fn axis_head(scale: &Scale) -> [(&'static str, PropertyValue); 3] {
    [
        (
            "allowMultipleValues",
            PropertyValue::Coding {
                system: format!("{SCHEMA}allowMultipleValues"),
                code: scale.multiple.clone(),
                display: None,
            },
        ),
        ("axis", axis_coding(&scale.axis)),
        ("required", PropertyValue::Boolean(scale.required)),
    ]
}

/// An axis as a `Coding` in the ICD schema, its display read from its name.
fn axis_coding(axis: &str) -> PropertyValue {
    let short = axis_short(axis);
    PropertyValue::Coding {
        system: SCHEMA.trim_end_matches('/').to_owned(),
        code: short.to_owned(),
        display: Some(axis_display(short)),
    }
}

/// An axis name in sentence case: `hasAlternativeSeverity1` is "Has
/// alternative severity 1".
// NOTE: no specification governs this: our own design; the ICD-API names an axis by its
// schema URI only, and the ecosystem's `icd-11` cases expect this display.
fn axis_display(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len().saturating_add(4));
    for (at, &c) in chars.iter().enumerate() {
        let before = at.checked_sub(1).and_then(|b| chars.get(b));
        let after = chars.get(at.saturating_add(1));
        let upper_before = before.is_some_and(|b| b.is_uppercase());
        let lower_after = after.is_some_and(|a| a.is_lowercase());
        let acronym = c.is_uppercase()
            && (after.is_some_and(|a| a.is_uppercase()) || (upper_before && !lower_after));
        let word = before.is_some_and(|&b| {
            (c.is_uppercase() && !b.is_uppercase())
                || (c.is_ascii_digit() != b.is_ascii_digit())
                || (c.is_uppercase() && upper_before && lower_after)
        });
        if word {
            out.push(' ');
        }
        if out.is_empty() {
            out.extend(c.to_uppercase());
        } else if c.is_uppercase() && !acronym {
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::axis_display;

    #[test]
    fn an_axis_name_reads_in_sentence_case() {
        assert_eq!(axis_display("laterality"), "Laterality");
        assert_eq!(axis_display("specificAnatomy"), "Specific anatomy");
        assert_eq!(
            axis_display("objectOrSubstanceProducingInjury"),
            "Object or substance producing injury"
        );
        assert_eq!(
            axis_display("hasAlternativeSeverity1"),
            "Has alternative severity 1"
        );
        assert_eq!(axis_display("typeOfICDCode"), "Type of ICD code");
    }
}
