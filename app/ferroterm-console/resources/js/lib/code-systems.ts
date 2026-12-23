// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import type { Tone } from '@ferrohealth/ui';

import type { Source } from '@/types/view';

/** The tone of each source: a release is served as built, a stored system is ours to edit. */
export const SOURCE_TONES: Record<Source, Tone> = { index: 'ok', stored: 'info', loaded: 'neutral' };

/** The address of one code system's page; the canonical rides in the query string. */
export function codeSystemHref(url: string): string {
    return `/code-system?${new URLSearchParams({ url })}`;
}

/** The address of the code system editor. */
export function codeSystemEditHref(url: string): string {
    return `/code-system/edit?${new URLSearchParams({ url })}`;
}

/** The address of one concept in its hierarchy; every part rides in the query string. */
export function conceptHref(
    system: string,
    code: string,
    version?: string | null,
    language?: string | null,
    children = 1,
): string {
    const query = new URLSearchParams({ system, code });
    if (version) query.set('version', version);
    if (language) query.set('language', language);
    if (children > 1) query.set('children', String(children));
    return `/hierarchy?${query}`;
}

/** The hierarchy of one code system, where its concepts are browsed. */
export function hierarchyHref(system: string): string {
    return `/hierarchy?${new URLSearchParams({ system })}`;
}
