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
