// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    RunResult,
    AppLink,
    Button,
    Card,
    CardContent,
    EmptyState,
    Field,
    FieldLabel,
    Input,
    PageHeader,
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
} from '@ferrohealth/ui';
import { Head, router } from '@inertiajs/react';
import { LanguagesIcon } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import { FailureNote } from '@/components/FailureNote';
import { MatchErrors, MatchTerms, useRelationship } from '@/components/MatchTerms';
import { useConsoleMessages } from '@/lang';
import { conceptHref } from '@/lib/code-systems';
import type { FrameProps } from '@/types/global';
import type { Part, SystemChoice, Terms } from '@/types/view';

/** What translate was asked (`view::operation::TranslateAsked`). */
type Asked = { system: string; code: string; target: string; map: string };

/** One match (`view::operation::MatchRow`). */
type Match = {
    code: string | null;
    display: string | null;
    system: string | null;
    systemName: string | null;
    relationship: string | null;
    noMap: boolean;
    map: string | null;
    terms: Terms;
};

/** What the run answered (`view::operation::Translated`). */
type Translated = {
    result: boolean | null;
    message: string | null;
    matches: Match[];
    errors: string[];
    usedMaps: string[];
    json: string;
};

/** One concept map the reader can pick (`http::handlers::operations::MapChoice`). */
type MapChoice = { url: string; name: string };

type Props = {
    asked: Asked;
    systems: Part<SystemChoice[]>;
    maps: MapChoice[];
    unlisted: boolean;
    request: string | null;
    result: Part<Translated> | null;
};

/** The value a select holds for "none", which a Select item cannot carry as an empty string. */
const NONE = '\u0000';

/** A select over `items` with "none" first, worded `none`. */
function Picker({
    id,
    value,
    none,
    items,
    onChange,
}: Readonly<{
    id: string;
    value: string;
    none: string;
    items: { value: string; label: string }[];
    onChange: (value: string) => void;
}>) {
    const all = [{ value: NONE, label: none }, ...items];
    return (
        <Select
            items={all}
            value={value || NONE}
            onValueChange={(next: string | null) => next !== null && onChange(next === NONE ? '' : next)}
        >
            <SelectTrigger id={id} className="w-full">
                <SelectValue />
            </SelectTrigger>
            <SelectContent>
                {all.map((item) => (
                    <SelectItem key={item.value} value={item.value}>
                        {item.label}
                    </SelectItem>
                ))}
            </SelectContent>
        </Select>
    );
}

/** The matches the server found, with the request and its JSON. */
function Matches({
    asked,
    request,
    answer,
    maps,
}: Readonly<{ asked: Asked; request: string; answer: Translated; maps: MapChoice[] }>) {
    const t = useConsoleMessages().translate;
    const relationship = useRelationship();
    const translated = answer.result !== false;
    // A server names the map it used as a canonical, often with `|version` after it.
    const mapName = (canonical: string | null) => {
        if (!canonical) return '–';
        const url = canonical.split('|')[0];
        return maps.find((map) => map.url === url)?.name ?? canonical;
    };
    const used = new Set([...answer.usedMaps, ...answer.matches.flatMap((found) => (found.map ? [found.map] : []))]);
    let title = t.none;
    if (answer.matches.length > 0) {
        title = translated ? t.found(answer.matches.length, asked.code) : t.untranslated(asked.code);
    }
    return (
        <RunResult
            title={title}
            meta={used.size > 0 ? t.fromMaps(used.size) : undefined}
            request={request}
            copyLabel={t.copyRequest}
            json={answer.json}
            jsonLabel={t.json}
        >
            {answer.matches.length > 0 && !translated ? <p className="text-sm">{t.said}</p> : null}
            {answer.matches.length > 0 ? (
                <Table>
                    <TableCaption className="sr-only">{t.caption}</TableCaption>
                    <TableHeader>
                        <TableRow>
                            <TableHead>{t.code}</TableHead>
                            <TableHead>{t.display}</TableHead>
                            <TableHead>{t.system}</TableHead>
                            <TableHead>{t.relationship}</TableHead>
                            <TableHead>{t.map}</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {answer.matches.map((found, index) => (
                            <TableRow key={`${found.system}-${found.code}-${index}`}>
                                <TableCell className="font-mono text-xs">
                                    {found.code && found.system ? (
                                        <AppLink
                                            href={conceptHref(found.system, found.code)}
                                            className="underline-offset-4 hover:underline"
                                        >
                                            {found.code}
                                        </AppLink>
                                    ) : (
                                        (found.code ?? '–')
                                    )}
                                </TableCell>
                                <TableCell className="min-w-48">
                                    <span className="flex flex-col gap-1">
                                        <span>{found.noMap ? t.noMap : (found.display ?? '–')}</span>
                                        <MatchTerms terms={found.terms} />
                                    </span>
                                </TableCell>
                                <TableCell className="break-all">{found.systemName ?? found.system ?? '–'}</TableCell>
                                <TableCell>
                                    {found.relationship
                                        ? relationship(
                                              t.relationships[found.relationship] ?? found.relationship,
                                              found.terms.dependsOn,
                                          )
                                        : '–'}
                                </TableCell>
                                <TableCell className="break-all">{mapName(found.map)}</TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                </Table>
            ) : null}
            <MatchErrors errors={answer.errors} />
            {answer.message ? <p className="text-sm text-muted-foreground">{answer.message}</p> : null}
        </RunResult>
    );
}

/** The translate page. */
export default function Translate({ asked, systems, maps, unlisted, request, result }: Readonly<Props>) {
    const t = useConsoleMessages().translate;
    const [draft, setDraft] = useState<Asked>(asked);
    const change = (patch: Partial<Asked>) => setDraft((was) => ({ ...was, ...patch }));
    const offered = (systems.state === 'ready' ? systems.value : []).map((choice) => ({
        value: choice.url,
        label: choice.name,
    }));
    const submit = (event: FormEvent) => {
        event.preventDefault();
        const query = Object.fromEntries(Object.entries(draft).filter(([, value]) => value !== ''));
        router.get('/translate', query, { preserveState: true, preserveScroll: true });
    };
    return (
        <>
            <Head title={t.title} />
            <PageHeader title={t.title} description={t.description} />
            {systems.state === 'failed' ? <FailureNote failure={systems.failure} /> : null}
            {unlisted ? <p className="text-sm text-muted-foreground">{t.unlisted}</p> : null}
            <Card>
                <CardContent>
                    <form
                        onSubmit={submit}
                        className="grid grid-cols-1 items-end gap-4 md:grid-cols-2 xl:grid-cols-[1fr_1fr_1fr_1fr_auto]"
                    >
                        <Field>
                            <FieldLabel htmlFor="from">{t.from}</FieldLabel>
                            <Picker
                                id="from"
                                value={draft.system}
                                none={t.any}
                                items={offered}
                                onChange={(system) => change({ system })}
                            />
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="code">{t.code}</FieldLabel>
                            <Input
                                id="code"
                                className="font-mono"
                                value={draft.code}
                                onChange={(event) => change({ code: event.target.value })}
                            />
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="to">{t.to}</FieldLabel>
                            <Picker
                                id="to"
                                value={draft.target}
                                none={t.any}
                                items={offered}
                                onChange={(target) => change({ target })}
                            />
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="map">{t.map}</FieldLabel>
                            <Picker
                                id="map"
                                value={draft.map}
                                none={t.anyMap}
                                items={maps.map((map) => ({ value: map.url, label: map.name }))}
                                onChange={(map) => change({ map })}
                            />
                        </Field>
                        <Button type="submit">{t.run}</Button>
                    </form>
                </CardContent>
            </Card>
            {result === null || request === null ? (
                <EmptyState icon={<LanguagesIcon aria-hidden="true" />} title={t.run} description={t.idle} />
            ) : result.state === 'failed' ? (
                <FailureNote failure={result.failure} />
            ) : (
                <Matches asked={asked} request={request} answer={result.value} maps={maps} />
            )}
        </>
    );
}

Translate.layout = (): FrameProps => ({ crumbs: [{ nav: 'translate' }] });
