// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { describe, expect, it } from 'vite-plus/test';

import { leaves } from './loading';

const visit = (path: string, rest: object = {}) => ({
    url: new URL(path, 'https://console.example.org'),
    method: 'get',
    only: [],
    ...rest,
});

describe('leaves', () => {
    it('is true for a link to another page', () => {
        expect(leaves(visit('/queries'), '/')).toBe(true);
    });

    it('is false for a filter of the same page, so its fields stay', () => {
        expect(leaves(visit('/queries?result=partial'), '/queries')).toBe(false);
    });

    it('is false for a form and for a partial reload', () => {
        expect(leaves(visit('/revisions/5/apply', { method: 'post' }), '/revisions')).toBe(false);
        expect(leaves(visit('/queries', { only: ['queries'] }), '/')).toBe(false);
    });
});
