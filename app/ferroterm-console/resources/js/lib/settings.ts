// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

/** Where a setting's value comes from (`fhir::sync::settings::Origin`). */
export type Origin = 'default' | 'file' | 'environment' | 'set' | 'runtime';

/** The sync service's runtime settings (`fhir::sync::settings::SyncSettings`). */
export type SyncSettings = {
    activation: 'auto' | 'manual';
    schedule: { every: string | null; at: string | null };
    timezone: string;
    retention: number;
    webhook: { url: string | null };
    subscriptions: Record<string, { systems: string[]; categories: string[] }>;
    sources: Record<string, Origin>;
};

/** What the Synchronisation tab edits, each value as its field holds it. */
export type SyncDraft = {
    activation: 'auto' | 'manual';
    every: string;
    at: string;
    timezone: string;
    retention: string;
    webhook: string;
};

/** The setting each field of the draft edits, by its dotted key. */
export const DRAFT_KEYS: Record<keyof SyncDraft, string> = {
    activation: 'activation',
    every: 'schedule.every',
    at: 'schedule.at',
    timezone: 'timezone',
    retention: 'retention',
    webhook: 'webhook.url',
};

/** Whether the deployment sets a value, so no operator may change it. */
export function fixed(origin: Origin | undefined): boolean {
    return origin === 'file' || origin === 'environment' || origin === 'set';
}

/** The draft of `settings`; the webhook starts empty, since only its origin is answered. */
export function draftOf(settings: SyncSettings): SyncDraft {
    return {
        activation: settings.activation,
        every: settings.schedule.every ?? '',
        at: settings.schedule.at ?? '',
        timezone: settings.timezone,
        retention: String(settings.retention),
        webhook: '',
    };
}

/**
 * The fields of `draft` that differ from `start`, as `PUT /settings` takes them: an emptied
 * field is named in `cleared`, so the default stands again.
 */
export function changed(start: SyncDraft, draft: SyncDraft): Record<string, string | number> {
    const sent: Record<string, string | number> = {};
    const cleared: string[] = [];
    for (const field of Object.keys(DRAFT_KEYS) as (keyof SyncDraft)[]) {
        if (draft[field] === start[field]) continue;
        if (field === 'retention') {
            const kept = Number(draft.retention);
            if (draft.retention.trim() !== '' && Number.isInteger(kept)) sent.retention = kept;
        } else if (draft[field].trim() === '') {
            cleared.push(field);
        } else {
            sent[field] = draft[field].trim();
        }
    }
    if (cleared.length > 0) sent.cleared = cleared.join(',');
    return sent;
}
