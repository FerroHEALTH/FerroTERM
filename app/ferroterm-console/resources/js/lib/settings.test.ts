// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { describe, expect, it } from 'vite-plus/test';

import { changed, draftOf, fixed, type SyncSettings } from './settings';

const settings: SyncSettings = {
    activation: 'auto',
    schedule: { every: null, at: '02:00' },
    timezone: 'Europe/Amsterdam',
    retention: 2,
    webhook: { url: 'https://hooks.example.org' },
    subscriptions: {},
    sources: { timezone: 'file' },
};

describe('the sync settings draft', () => {
    it('sends nothing when nothing changed', () => {
        const start = draftOf(settings);
        expect(changed(start, { ...start })).toEqual({});
    });

    it('sends each changed field, the retention as a number', () => {
        const start = draftOf(settings);
        expect(changed(start, { ...start, activation: 'manual', retention: '3', at: '' })).toEqual({
            activation: 'manual',
            retention: 3,
            cleared: 'at',
        });
    });

    it('leaves a retention that is no whole number to the field', () => {
        const start = draftOf(settings);
        expect(changed(start, { ...start, retention: 'two' })).toEqual({});
    });

    it('treats a file, an environment variable and a --set argument as fixed', () => {
        expect(['file', 'environment', 'set'].map((origin) => fixed(origin as never))).toEqual([true, true, true]);
        expect(fixed('runtime')).toBe(false);
        expect(fixed('default')).toBe(false);
        expect(fixed(undefined)).toBe(false);
    });
});
