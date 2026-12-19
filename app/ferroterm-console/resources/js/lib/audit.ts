// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import type { Tone } from '@ferrohealth/ui';

/** The service that recorded an event (`fhir::sync::audit::Service`). */
export type Service = 'ferroterm' | 'ferroterm-sync';

/** How an event ended (`fhir::sync::audit::Outcome`). */
export type Outcome = 'success' | 'refused' | 'failed' | 'other';

/** What happened (`fhir::sync::audit::Kind`). */
export type Kind = 'write' | 'reload' | 'sync_run' | 'settings' | 'other';

/** Where an event's audit message is (`fhir::sync::audit::Delivery`). */
export type Delivery =
    | { state: 'not_configured' | 'queued' | 'quarantined' | 'unsent' | 'other' }
    | { state: 'sent'; at: string };

/** One event (`fhir::sync::audit::Event`). */
export type AuditRow = {
    id: string;
    service: Service;
    recorded: string;
    kind: Kind;
    action: string;
    outcome: Outcome;
    status: number | null;
    description: string | null;
    actor: { subject: string | null; clientId: string | null };
    source: string;
    target: { resourceType: string | null; id: string | null; run: string | null };
    requestId: string | null;
    delivery: Delivery;
};

/** The tone of each outcome's badge. */
export const OUTCOME_TONES: Record<Outcome, Tone> = {
    success: 'ok',
    refused: 'warn',
    failed: 'bad',
    other: 'neutral',
};

/** The address of one event's page; the service and the id ride in the query string. */
export function eventHref(row: Pick<AuditRow, 'service' | 'id'>): string {
    return `/audit/event?${new URLSearchParams({ service: row.service, id: row.id }).toString()}`;
}

/** What an event concerned, as one line: the resource of a write, the run of a sync event. */
export function subjectOf(row: AuditRow, run: (id: string) => string): string | null {
    const { resourceType, id, run: ran } = row.target;
    if (resourceType !== null) return [resourceType, id].filter(Boolean).join('/');
    return ran === null ? null : run(ran);
}

/** The address of one event's document as a download. */
export function recordHref(row: Pick<AuditRow, 'service' | 'id'>): string {
    return `/audit/event/record?${new URLSearchParams({ service: row.service, id: row.id }).toString()}`;
}

/** `json` laid out two spaces deep, so the document reads down the block; text that is no JSON stays as it came. */
export function pretty(json: string): string {
    try {
        return JSON.stringify(JSON.parse(json), null, 2);
    } catch {
        return json;
    }
}
