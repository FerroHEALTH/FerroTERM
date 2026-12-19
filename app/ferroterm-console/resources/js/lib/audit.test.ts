// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { describe, expect, it } from 'vite-plus/test';

import { eventHref, pretty, recordHref, subjectOf, type AuditRow } from './audit';

const row: AuditRow = {
    id: '0193-a',
    service: 'ferroterm-sync',
    recorded: '2026-12-19T09:00:00Z',
    kind: 'sync_run',
    action: 'execute',
    outcome: 'success',
    status: null,
    description: null,
    actor: { subject: null, clientId: null },
    source: 'schedule',
    target: { resourceType: null, id: null, run: 'r1' },
    requestId: null,
    delivery: { state: 'not_configured' },
};

describe('the addresses of an event', () => {
    it('carry the service and the id in the query string', () => {
        expect(eventHref(row)).toBe('/audit/event?service=ferroterm-sync&id=0193-a');
        expect(recordHref(row)).toBe('/audit/event/record?service=ferroterm-sync&id=0193-a');
    });
});

describe('subjectOf', () => {
    it('names the resource of a write', () => {
        expect(subjectOf({ ...row, target: { resourceType: 'CodeSystem', id: 'ward', run: null } }, (id) => id)).toBe(
            'CodeSystem/ward',
        );
    });

    it('names the run of a sync event', () => {
        expect(subjectOf(row, (id) => `Run ${id}`)).toBe('Run r1');
    });

    it('names nothing for a reload', () => {
        expect(subjectOf({ ...row, target: { resourceType: null, id: null, run: null } }, (id) => id)).toBeNull();
    });
});

describe('the event document', () => {
    it('is laid out two spaces deep', () => {
        expect(pretty('{"id":"e1","target":{}}')).toBe('{\n  "id": "e1",\n  "target": {}\n}');
    });

    it('stays as it came when it is no JSON', () => {
        expect(pretty('not json')).toBe('not json');
    });
});
