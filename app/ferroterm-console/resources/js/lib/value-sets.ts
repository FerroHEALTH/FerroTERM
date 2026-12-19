// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import type { Tone } from '@ferrohealth/ui';

/** The resource types with a history (`view::history::ResourceType`). */
export type ResourceType = 'CodeSystem' | 'ValueSet' | 'ConceptMap';

/** The tone of each publication status: active is in use, draft is being written, the rest are out of use. */
export const STATUS_TONES: Record<string, Tone> = {
    active: 'ok',
    draft: 'info',
    retired: 'neutral',
    unknown: 'neutral',
};

/** The address of one value set's page; the id rides in the query string. */
export function valueSetHref(id: string, query: Record<string, string> = {}): string {
    return `/value-set?${new URLSearchParams({ id, ...query })}`;
}

/** The address of the composer over a stored value set. */
export function valueSetEditHref(id: string): string {
    return `/value-set/edit?${new URLSearchParams({ id })}`;
}

/** The address of one resource's history. */
export function historyHref(type: ResourceType, id: string, at?: string): string {
    const query = new URLSearchParams({ type, id });
    if (at) query.set('at', at);
    return `/history/resource?${query}`;
}
