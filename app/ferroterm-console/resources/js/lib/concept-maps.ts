// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

/** The address of one concept map's page; the id rides in the query string. */
export function conceptMapHref(id: string, query: Record<string, string> = {}): string {
    return `/concept-map?${new URLSearchParams({ id, ...query })}`;
}

/** The address of the editor over a stored concept map. */
export function conceptMapEditHref(id: string): string {
    return `/concept-map/edit?${new URLSearchParams({ id })}`;
}

/** The address of translate, started from a concept map and the one source system its groups share. */
export function translateHref(url: string, system: string | null): string {
    return `/translate?${new URLSearchParams({ map: url, ...(system ? { system } : {}) })}`;
}
