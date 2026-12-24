// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { describe, expect, it } from 'vitest';

import { mappingLines, type Mapped } from './mapping-lines';

const mapped = (target: string, word: string, conditional = false): Mapped => ({
    source: 'a',
    target,
    word,
    conditional,
});
const labels = (mappings: Mapped[]) =>
    mappingLines(mappings, (words) => `${words}, under a condition`).map((line) => line.label);

describe('the lines of a concept map graph', () => {
    it('draws one line for the mappings between the same two codes', () => {
        expect(labels([mapped('b', 'Equivalent', true), mapped('b', 'Wider', true)])).toEqual([
            'Equivalent / Wider, under a condition',
        ]);
    });

    it('keeps apart what holds always and what holds under a condition', () => {
        expect(labels([mapped('b', 'Wider'), mapped('b', 'Equivalent', true)])).toEqual([
            'Wider / Equivalent, under a condition',
        ]);
    });

    it('draws a line for every other pair, each word once', () => {
        expect(labels([mapped('b', 'Wider'), mapped('c', 'Wider'), mapped('b', 'Wider')])).toEqual(['Wider', 'Wider']);
    });
});
