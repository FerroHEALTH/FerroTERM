// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

//! The one integration-test binary for `ferroterm-server`; one module per topic.
//!
//! The FHIR tests drive the router with `tower::ServiceExt::oneshot` over a
//! synthetic SNOMED edition written by `ferroterm-testkit`; no socket, no
//! SNOMED content.
#![allow(
    clippy::panic_in_result_fn,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test assertions"
)]

mod audit;
mod batch;
mod batch_validate;
mod book_tutorial;
mod canonical;
mod cli_reference;
mod closure;
mod code_system;
mod concept_map;
mod config;
mod config_check;
mod console_fixtures;
mod descriptive;
mod ecosystem;
mod elements;
mod exit;
mod expand_echo;
mod fixture;
mod freshness;
mod health;
mod healthcheck;
mod history;
mod hl7v2;
mod icd11_lookup;
mod incomplete;
mod lab_tests;
mod logical_id;
mod metadata;
mod metrics;
mod modifiers;
mod mvc;
mod naming_system;
mod openehr;
mod operations;
mod package_refusals;
mod persisted;
mod primitives;
mod provenance;
mod r4;
mod r5;
mod r6;
mod redb4;
mod releases;
mod reload;
mod scope;
mod shutdown;
mod smart;
mod snomed_expression;
mod stack;
mod telemetry;
mod tls;
mod translate;
mod translate_conditions;
mod unknown_systems;
mod usage_report;
mod validate_echo;
mod value_set;
mod value_set_search;
mod xml;
