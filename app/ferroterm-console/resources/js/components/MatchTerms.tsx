// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { useConsoleMessages } from '@/lang';
import type { NamedValue, Terms } from '@/types/view';

/** The word for a relationship, which says that it holds under a condition when `dependsOn` names one. */
export function useRelationship(): (word: string, dependsOn: readonly NamedValue[]) => string {
    const { conditional } = useConsoleMessages().terms;
    return (word, dependsOn) => (dependsOn.length > 0 ? conditional(word) : word);
}

/** One line of `values` under `label`, each value by its name. */
function Values({ label, values }: Readonly<{ label: string; values: readonly NamedValue[] }>) {
    const t = useConsoleMessages().terms;
    if (values.length === 0) return null;
    return (
        <span className="wrap-anywhere">
            <span className="font-medium">{label}</span>{' '}
            {values.map((held) => t.rule(held.name, held.value ?? t.unread)).join('; ')}
        </span>
    );
}

/** What a mapping depends on and what it also gives. */
export function Rules({
    dependsOn,
    products,
}: Readonly<{ dependsOn: readonly NamedValue[]; products: readonly NamedValue[] }>) {
    const t = useConsoleMessages().terms;
    if (dependsOn.length === 0 && products.length === 0) return null;
    return (
        <span className="flex flex-col gap-0.5 text-xs">
            <Values label={t.dependsOn} values={dependsOn} />
            <Values label={t.products} values={products} />
        </span>
    );
}

/** What a match says beside its target: its rules, the map's own properties, the comments and the note. */
export function MatchTerms({ terms }: Readonly<{ terms: Terms }>) {
    const t = useConsoleMessages().terms;
    const said = [...terms.comments, ...(terms.note ? [terms.note] : [])];
    return (
        <>
            <Rules dependsOn={terms.dependsOn} products={terms.products} />
            {terms.properties.length > 0 || said.length > 0 ? (
                <span className="flex flex-col gap-0.5 text-xs text-muted-foreground">
                    <Values label={t.properties} values={terms.properties} />
                    {said.map((line, index) => (
                        <span key={index}>{line}</span>
                    ))}
                </span>
            ) : null}
        </>
    );
}

/** What the server found wrong with the targets it answered. */
export function MatchErrors({ errors }: Readonly<{ errors: readonly string[] }>) {
    const t = useConsoleMessages().terms;
    if (errors.length === 0) return null;
    return (
        <div className="flex flex-col gap-1 text-sm">
            <p className="font-medium">{t.errors}</p>
            <ul className="list-disc pl-5">
                {errors.map((error, index) => (
                    <li key={index}>{error}</li>
                ))}
            </ul>
        </div>
    );
}
