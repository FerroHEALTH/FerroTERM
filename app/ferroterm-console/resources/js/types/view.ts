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
    problem: string | null;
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

/** How the concept search reads what was typed (`view::concept::Mode`). */
export type Mode = 'words' | 'code' | 'ecl';

/** One served version a reader can pick (`view::concept::VersionChoice`). */
export type VersionChoice = { code: string; isDefault: boolean };

/** One code system the search can read (`view::concept::SystemChoice`). */
export type SystemChoice = {
    url: string;
    name: string;
    expressions: boolean;
    languages: string[];
    versions: VersionChoice[];
};

/** What a match was found on (`view::concept::Matched`). */
export type Matched = { kind: 'display' } | { kind: 'designation'; usage: string | null; language: string | null };

/** One concept the search found (`view::concept::FindRow`). */
export type FindRow = {
    key: string;
    system: string;
    systemName: string;
    code: string;
    display: string | null;
    matched: Matched | null;
    inactive: boolean;
};

/** One concept by its code and display (`view::concept::Node`). */
export type ConceptNode = { code: string; display: string | null };

/** One designation (`view::concept::Name`). */
export type ConceptName = { language: string | null; usage: string | null; value: string };

/** One property `$lookup` answered (`view::concept::PropertyLine`). */
export type PropertyLine = { code: string; value: string | null; description: string | null };

/** One value a match depends on or also gives (`fhir::translate::NamedValue`). */
export type NamedValue = { name: string; value: string | null };

/** What a match says beside its target (`view::concept::Terms`). */
export type Terms = {
    dependsOn: NamedValue[];
    products: NamedValue[];
    properties: NamedValue[];
    comments: string[];
    note: string | null;
};

/** What the concept maps say of one code (`view::concept::Mappings`). */
export type Mappings = { matches: Mapping[]; errors: string[] };

/** One translation (`view::concept::Mapping`). */
export type Mapping = {
    system: string | null;
    code: string | null;
    display: string | null;
    relationship: string | null;
    noMap: boolean;
    map: string | null;
    terms: Terms;
};

/** One concept (`view::concept::ConceptView`). */
export type ConceptView = {
    system: string;
    systemName: string;
    systemVersion: string | null;
    code: string;
    display: string | null;
    inactive: boolean | null;
    designations: ConceptName[];
    properties: PropertyLine[];
    parents: ConceptNode[];
    children: ConceptNode[];
    /** How many children it has, null when the server said only that there are more than the page holds. */
    childrenTotal: number | null;
    childrenPage: number;
    childrenFailure: Failure | null;
};

/** The sheet over the search (`view::concept::ConceptSheet`). */
export type ConceptSheetView = { concept: ConceptView; mappings: Part<Mappings> };

/** One line of the hierarchy (`view::concept::TreeRow`). */
export type TreeRow = ConceptNode & { depth: number; open: boolean; current: boolean };

/** How the hierarchy was read (`view::concept::Walk`). */
export type Walk = { kind: 'filter'; property: string } | { kind: 'properties' };

/** What the hierarchy leaves out (`view::concept::TreeNote`). */
export type TreeNote =
    | { kind: 'more'; node: ConceptNode; shown: number; total: number | null }
    | { kind: 'unread' | 'pathUnread' | 'pathLonger'; node: ConceptNode };
