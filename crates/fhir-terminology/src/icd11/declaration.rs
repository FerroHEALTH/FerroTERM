// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! What an ICD-11 linearization declares about itself: its properties, its
//! grammar, its implicit value set form and its expansion properties.

use std::collections::BTreeSet;

use ::icd11::Linearization;

use crate::provider::declaration::{
    Capability, Compositional, ContentMode, Declaration, HierarchyMeaning, ImplicitArgument,
    ImplicitForm, PropertyDefinition, PropertyKind,
};

/// What the code system declares.
pub(super) fn declaration(linearization: Linearization, languages: Vec<String>) -> Declaration {
    let mut properties: Vec<PropertyDefinition> = [
        (
            "code",
            PropertyKind::Code,
            "The code: the entity id (MMS, ICF) or URI (Foundation)",
        ),
        (
            "classificationCode",
            PropertyKind::Code,
            "The short classification code, where there is one",
        ),
        ("parent", PropertyKind::Code, "A parent of the entity"),
        ("child", PropertyKind::Code, "A child of the entity"),
        (
            "classKind",
            PropertyKind::Code,
            "chapter, block, category, or window",
        ),
        (
            "notSelectable",
            PropertyKind::Boolean,
            "The entity is a grouper and cannot be used to code with",
        ),
        ("definition", PropertyKind::String, "The definition"),
        ("exclusion", PropertyKind::String, "An exclusion"),
        (
            "source",
            PropertyKind::Coding,
            "The Foundation entity this entity was derived from",
        ),
        ("browserUrl", PropertyKind::String, "The ICD-11 browser URL"),
    ]
    .into_iter()
    .map(|(code, kind, description)| PropertyDefinition {
        code: code.to_owned(),
        // NOTE: WHO's JSON-LD context names the short code `http://id.who.int/icd/schema/code`
        // (<http://id.who.int/icd/contexts/contextForLinearizationEntity.json>).
        uri: (code == "classificationCode").then(|| format!("{}code", ::icd11::SCHEMA)),
        description: Some(description.to_owned()),
        kind,
    })
    .collect();
    let capabilities = BTreeSet::from([Capability::Subsumption, Capability::Enumeration]);
    let mut implicit_forms = Vec::new();
    if linearization != Linearization::Foundation {
        // NOTE: `postcoordination` has no value of its own, and `CodeSystem.property.type`
        // (<https://hl7.org/fhir/R4B/codesystem-definitions.html#CodeSystem.property.type>)
        // names no type for one, so it is returned and not declared.
        properties.push(PropertyDefinition {
            code: String::from("stem"),
            uri: None,
            description: Some(String::from("The root of a postcoordinated expression")),
            kind: PropertyKind::Coding,
        });
        // NOTE: no FHIR/SNOMED spec governs this: our own design, the WHO
        // ICD-API's scale URI (<https://icd.who.int/icdapi>) with two placeholders.
        implicit_forms.push(ImplicitForm::new(
            "[entity]/postcoordinationScale/[axis]",
            ImplicitArgument::Expression,
        ));
    }
    Declaration {
        // NOTE: tx-ecosystem `tests/icd-11/doco.txt` at 9c2bbce: "every entry with a short code
        // carries it as the classificationCode property, asked for or not"; `icd-11.md` is silent.
        expansion_properties: if linearization == Linearization::Foundation {
            Vec::new()
        } else {
            vec![String::from("classificationCode")]
        },
        content: ContentMode::NotPresent,
        case_sensitive: true,
        hierarchy_meaning: Some(HierarchyMeaning::ClassifiedWith),
        // NOTE: a linearization defines postcoordination clusters
        // (<https://icd.who.int/icdapi>), and this provider validates and
        // locates one; the foundation defines no such grammar.
        compositional: if linearization == Linearization::Foundation {
            Compositional::None
        } else {
            Compositional::Supported
        },
        languages,
        properties,
        filters: Vec::new(),
        capabilities,
        implicit_forms,
    }
}
