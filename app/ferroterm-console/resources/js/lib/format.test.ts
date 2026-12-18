// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { describe, expect, it } from 'vite-plus/test';

import { fill } from './format';

describe('fill', () => {
    it('replaces each placeholder by its value', () => {
        expect(fill('FHIR {version}, {count} systems', { version: 'R4B', count: 3 })).toBe('FHIR R4B, 3 systems');
    });

    it('leaves a placeholder it has no value for as written', () => {
        expect(fill('Status {status}', {})).toBe('Status {status}');
    });
});
