// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { describe, expect, it } from 'vite-plus/test';

import { clientHref, clientName, share } from './usage';

describe('clientHref', () => {
    it('names a token client by its id and the window', () => {
        expect(clientHref({ id: 'ward app', kind: 'token' }, 24)).toBe('/usage/client?id=ward+app&hours=24');
    });

    it('names the anonymous row by its kind', () => {
        expect(clientHref({ id: null, kind: 'anonymous' }, 168)).toBe('/usage/client?kind=anonymous&hours=168');
    });
});

describe('share', () => {
    it('writes a percentage with one decimal', () => {
        expect(share(3612, 1_210_000)).toBe('0.3%');
        expect(share(1, 3)).toBe('33.3%');
    });

    it('writes nothing of nothing as zero', () => {
        expect(share(0, 0)).toBe('0%');
    });
});

describe('clientName', () => {
    const words = { anonymous: 'Anonymous calls', unlisted: 'Other clients' };

    it('names a token client by its id and the other rows by their kind', () => {
        expect(clientName({ id: 'ward-app', kind: 'token' }, words)).toBe('ward-app');
        expect(clientName({ id: null, kind: 'anonymous' }, words)).toBe('Anonymous calls');
        expect(clientName({ id: null, kind: 'unlisted' }, words)).toBe('Other clients');
    });
});
