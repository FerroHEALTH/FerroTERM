// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { describe, expect, it } from 'vite-plus/test';

import { en } from '../lang/en';

import { reached, refusalText, releaseDay, runHref } from './sync';

describe('reached', () => {
    it('names the first step that is not done', () => {
        const steps = [
            { step: 'upload', state: 'done' },
            { step: 'build', state: 'now' },
            { step: 'stage', state: 'todo' },
        ] as const;
        expect(reached(steps)).toEqual({ index: 2, count: 3, step: steps[1] });
    });

    it('names the last step once every step is done', () => {
        const steps = [{ step: 'upload', state: 'done' }] as const;
        expect(reached(steps).index).toBe(1);
    });
});

describe('refusalText', () => {
    it('words a problem the service names, and names the status of any other', () => {
        expect(refusalText(en.sync, 'last-served-release')).toContain('last release');
        expect(refusalText(en.sync, '502')).toBe('The sync service refused the request (502).');
    });
});

describe('releaseDay', () => {
    it('writes a recorded release date as an ISO date', () => {
        expect(releaseDay('20261201')).toBe('2026-12-01');
        expect(releaseDay('2026-12')).toBe('2026-12');
    });
});

describe('runHref', () => {
    it('puts the id in the query string', () => {
        expect(runHref('20261219T090000Z')).toBe('/sync-run?id=20261219T090000Z');
    });
});
