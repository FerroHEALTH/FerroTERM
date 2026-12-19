// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

/** The figures of a client, an operation or a window (`view::usage::FigureCells`). */
export type Figures = { requests: number; refused: number; failed: number; p95Ms: number | null };

/** How a page names a client (`view::usage::ClientKey`). */
export type ClientKey = { id: string | null; kind: 'token' | 'anonymous' | 'unlisted' };

/** One client's row (`view::usage::ClientRow`). */
export type ClientRow = Figures & {
    key: ClientKey;
    scopes: string[];
    topOperation: string | null;
    firstSeen: string | null;
    lastCall: string | null;
    versions: string[];
};

/** One operation group's row (`view::usage::OperationRow`). */
export type OperationRow = Figures & { operation: string };

/** The address of one client's page over `hours`; the client rides in the query string. */
export function clientHref(key: ClientKey, hours: number): string {
    const query = new URLSearchParams();
    if (key.id !== null) query.set('id', key.id);
    if (key.kind !== 'token') query.set('kind', key.kind);
    query.set('hours', String(hours));
    return `/usage/client?${query.toString()}`;
}

/** The share of `part` in `whole` as a percentage with one decimal, `0%` of nothing. */
export function share(part: number, whole: number): string {
    return whole === 0 ? '0%' : `${(Math.round((part / whole) * 1000) / 10).toString()}%`;
}

/** The name a client row shows: its `client_id`, or what its kind counts in `words`. */
export function clientName(key: ClientKey, words: { anonymous: string; unlisted: string }): string {
    return key.id ?? (key.kind === 'anonymous' ? words.anonymous : words.unlisted);
}
