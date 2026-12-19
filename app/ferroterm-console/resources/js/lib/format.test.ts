// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { describe, expect, it } from 'vite-plus/test';

import { byteSize, fill } from './format';

describe('fill', () => {
    it('replaces each placeholder by its value', () => {
        expect(fill('FHIR {version}, {count} systems', { version: 'R4B', count: 3 })).toBe('FHIR R4B, 3 systems');
    });

    it('leaves a placeholder it has no value for as written', () => {
        expect(fill('Status {status}', {})).toBe('Status {status}');
    });
});

describe('byteSize', () => {
    it('writes a size in the largest unit that keeps it at 1 or more', () => {
        expect(byteSize('en', 612_000_000)).toBe('612 MB');
        expect(byteSize('en', 3_100_000_000)).toBe('3.1 GB');
        expect(byteSize('en', 512)).toBe('512 byte');
    });

    it('writes the decimal in the language of the page', () => {
        expect(byteSize('nl', 3_100_000_000)).toBe('3,1 GB');
    });
});
