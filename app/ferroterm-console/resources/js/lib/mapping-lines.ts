// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

/** One mapping as a line of the graph needs it: its two codes, its word and whether a condition holds it. */
export type Mapped = { source: string; target: string; word: string; conditional: boolean };

/** One line of the graph: every mapping between the same two codes. */
export type MappingLine = { id: string; source: string; target: string; label: string };

/**
 * The lines the graph draws for `mappings`: one for each pair of codes, in the order they come, since
 * two lines between the same codes lie on top of each other. The label names each relationship once,
 * those that hold under a condition as `conditional` words them.
 */
export function mappingLines(mappings: readonly Mapped[], conditional: (words: string) => string): MappingLine[] {
    const pairs = new Map<string, Mapped[]>();
    for (const mapping of mappings) {
        const pair = JSON.stringify([mapping.source, mapping.target]);
        pairs.set(pair, [...(pairs.get(pair) ?? []), mapping]);
    }
    return [...pairs].flatMap(([id, held]) => {
        const [first] = held;
        if (!first) return [];
        const words = (under: boolean) =>
            [...new Set(held.filter((each) => each.conditional === under).map((each) => each.word))].join(' / ');
        const under = words(true);
        const label = [words(false), under ? conditional(under) : ''].filter(Boolean).join(' / ');
        return [{ id, source: first.source, target: first.target, label }];
    });
}
