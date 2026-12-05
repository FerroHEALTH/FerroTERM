// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The parts of a structured property value, three levels deep, as `$lookup`
//! carries them (`property.subproperty` and its own parts).

use super::PropertyValue;

/// One part of a structured property value (`property.subproperty`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subproperty {
    /// The part's code.
    pub code: String,
    /// The part's value.
    pub value: PropertyValue,
    /// A human description of the part.
    pub description: Option<String>,
    /// The part's own parts, one level down: an ICD-11 `/` member's own
    /// `postcoordination` under its `value` (ecosystem IG, `icd-11.md`, Properties).
    pub subproperties: Vec<NestedSubproperty>,
}

/// A part of a [`Subproperty`] (`property.subproperty.subproperty`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NestedSubproperty {
    /// The part's code.
    pub code: String,
    /// The part's value; none for a part whose content is its own parts.
    pub value: Option<PropertyValue>,
    /// A human description of the part.
    pub description: Option<String>,
    /// The part's own parts.
    pub subproperties: Vec<LeafSubproperty>,
}

/// A part of a [`NestedSubproperty`], the deepest level `$lookup` carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeafSubproperty {
    /// The part's code.
    pub code: String,
    /// The part's value.
    pub value: PropertyValue,
    /// A human description of the part.
    pub description: Option<String>,
}
