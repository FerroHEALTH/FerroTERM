// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

/** One `OperationOutcome` issue, as the server worded it (`fhir::outcome::IssueLine`). */
export type IssueLine = { severity: string; code: string; text: string | null; details: string[] };

/** Why a read of the terminology server failed (`view::Failure`). */
export type Failure = {
    kind: 'unreachable' | 'refused' | 'unwritten' | 'undecoded';
    url: string;
    status: number | null;
    issues: IssueLine[];
};

/** One read of a page: what the server answered, or why it did not (`view::Part`). */
export type Part<T> = { state: 'ready'; value: T } | { state: 'failed'; failure: Failure };

/** A FHIR version the server serves (`fhir::version::FhirVersion`). */
export type FhirVersion = 'R4' | 'R4B' | 'R5' | 'R6';

/** One window of a list page (`view::listing::Window`). */
export type Window<T> = {
    rows: T[];
    page: { index: number; size: 25 | 50 | 100; total: number };
    sorting: { id: string; desc: boolean }[];
    q: string;
};

/** Where a code system, value set or concept map comes from (`view::code_system::Source`). */
export type Source = 'index' | 'stored' | 'loaded';
