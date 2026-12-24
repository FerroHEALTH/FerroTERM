// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    Button,
    CopyButton,
    Sheet,
    SheetContent,
    SheetDescription,
    SheetFooter,
    SheetHeader,
    SheetTitle,
    StatusBadge,
} from '@ferrohealth/ui';

import { FailureNote } from '@/components/FailureNote';
import { MatchErrors, MatchTerms, useRelationship } from '@/components/MatchTerms';
import { useConsoleMessages } from '@/lang';
import { conceptHref } from '@/lib/code-systems';
import type { ConceptName, ConceptNode, ConceptSheetView, Mappings, Part } from '@/types/view';

/** The status badge of a concept: active, inactive, or none when the server did not say. */
export function ConceptStatus({ inactive }: Readonly<{ inactive: boolean | null }>) {
    const t = useConsoleMessages().concepts;
    if (inactive === null) return null;
    return inactive ? (
        <StatusBadge tone="neutral">{t.inactive}</StatusBadge>
    ) : (
        <StatusBadge tone="ok">{t.active}</StatusBadge>
    );
}

/** A concept's designations, one line each with its use and language. */
export function NameList({ names }: Readonly<{ names: ConceptName[] }>) {
    const t = useConsoleMessages().concept;
    if (names.length === 0) return <p className="text-sm text-muted-foreground">{t.noNames}</p>;
    return (
        <ul className="flex flex-col gap-1.5 text-sm">
            {names.map((name, index) => (
                <li key={`${name.language}-${name.usage}-${index}`} className="flex flex-wrap items-baseline gap-x-2">
                    <span>{name.value}</span>
                    <span className="text-xs text-muted-foreground">
                        {[name.usage, name.language].filter(Boolean).join(' · ')}
                    </span>
                </li>
            ))}
        </ul>
    );
}

/** A concept map's answer for a concept, one line per target. */
export function MappingList({ mappings }: Readonly<{ mappings: Part<Mappings> }>) {
    const t = useConsoleMessages().concept;
    const relationship = useRelationship();
    if (mappings.state === 'failed') return <FailureNote failure={mappings.failure} />;
    const { matches, errors } = mappings.value;
    if (matches.length === 0 && errors.length === 0)
        return <p className="text-sm text-muted-foreground">{t.noMappings}</p>;
    return (
        <div className="flex flex-col gap-3">
            <ul className="flex flex-col gap-1.5 text-sm">
                {matches.map((mapping, index) => (
                    <li key={`${mapping.map}-${mapping.code}-${index}`} className="flex flex-col gap-1">
                        <span className="flex flex-wrap items-baseline gap-x-2">
                            {mapping.noMap ? (
                                <span>{t.noMap}</span>
                            ) : (
                                <>
                                    <code className="text-xs">{mapping.code}</code>
                                    <span>{mapping.display}</span>
                                </>
                            )}
                            <span className="text-xs text-muted-foreground">
                                {[
                                    mapping.relationship
                                        ? relationship(mapping.relationship, mapping.terms.dependsOn)
                                        : null,
                                    mapping.system,
                                ]
                                    .filter(Boolean)
                                    .join(' · ')}
                            </span>
                        </span>
                        <MatchTerms terms={mapping.terms} />
                    </li>
                ))}
            </ul>
            <MatchErrors errors={errors} />
        </div>
    );
}

/** Concepts named by code and display, each a link to its own page. */
export function NodeLinks({ system, nodes }: Readonly<{ system: string; nodes: ConceptNode[] }>) {
    return (
        <ul className="flex flex-col gap-1 text-sm">
            {nodes.map((node) => (
                <li key={node.code}>
                    <AppLink href={conceptHref(system, node.code)} className="underline-offset-4 hover:underline">
                        {node.display ?? node.code}
                    </AppLink>{' '}
                    <code className="text-xs text-muted-foreground">{node.code}</code>
                </li>
            ))}
        </ul>
    );
}

/** One concept in a side sheet over a list: its names, its parents and what it maps to. */
export function ConceptSheet({ preview, onClose }: Readonly<{ preview: Part<ConceptSheetView>; onClose: () => void }>) {
    const t = useConsoleMessages().concept;
    return (
        <Sheet open onOpenChange={(open: boolean) => (open ? undefined : onClose())}>
            <SheetContent size="md" className="overflow-y-auto">
                {preview.state === 'failed' ? (
                    <>
                        <SheetHeader>
                            <SheetTitle>{t.hierarchy}</SheetTitle>
                        </SheetHeader>
                        <div className="px-4">
                            <FailureNote failure={preview.failure} />
                        </div>
                    </>
                ) : (
                    <SheetBody view={preview.value} />
                )}
            </SheetContent>
        </Sheet>
    );
}

/** The sheet's content for a concept the server answered. */
function SheetBody({ view }: Readonly<{ view: ConceptSheetView }>) {
    const t = useConsoleMessages().concept;
    const concept = view.concept;
    return (
        <>
            <SheetHeader>
                <SheetTitle>{concept.display ?? concept.code}</SheetTitle>
                <SheetDescription className="flex flex-wrap items-center gap-2">
                    <code className="text-xs">{concept.code}</code>
                    <span>{concept.systemName}</span>
                    <ConceptStatus inactive={concept.inactive} />
                </SheetDescription>
            </SheetHeader>
            <div className="flex flex-col gap-5 px-4">
                <section aria-labelledby="sheet-names" className="flex flex-col gap-2">
                    <h3 id="sheet-names" className="text-sm font-medium">
                        {t.tabs.names}
                    </h3>
                    <NameList names={concept.designations} />
                </section>
                {concept.parents.length > 0 ? (
                    <section aria-labelledby="sheet-parents" className="flex flex-col gap-2">
                        <h3 id="sheet-parents" className="text-sm font-medium">
                            {concept.parents.length === 1 ? t.parent : t.parents}
                        </h3>
                        <NodeLinks system={concept.system} nodes={concept.parents} />
                    </section>
                ) : null}
                <section aria-labelledby="sheet-maps" className="flex flex-col gap-2">
                    <h3 id="sheet-maps" className="text-sm font-medium">
                        {t.tabs.mappings}
                    </h3>
                    <MappingList mappings={view.mappings} />
                </section>
            </div>
            <SheetFooter className="flex-row gap-2">
                <Button
                    render={<AppLink href={conceptHref(concept.system, concept.code, concept.systemVersion)} />}
                    nativeButton={false}
                >
                    {t.open}
                </Button>
                <CopyButton text={concept.code} label={t.copyCode} />
            </SheetFooter>
        </>
    );
}
