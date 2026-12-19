// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    Button,
    Card,
    CardAction,
    CardContent,
    CardDescription,
    CardHeader,
    CardTitle,
    Collapsible,
    CollapsibleContent,
    CollapsibleTrigger,
    CopyButton,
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
import { ChevronRightIcon, LanguagesIcon } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { conceptHref } from '@/lib/code-systems';
import type { FrameProps } from '@/types/global';
import type { Part, SystemChoice } from '@/types/view';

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
    comment: string | null;
};

/** What the run answered (`view::operation::Translated`). */
type Translated = {
    result: boolean | null;
    message: string | null;
    matches: Match[];
    usedMaps: string[];
    json: string;
};

/** One concept map the reader can pick (`http::handlers::operations::MapChoice`). */
type MapChoice = { url: string; name: string };

type Props = {
    asked: Asked;
    systems: Part<SystemChoice[]>;
    maps: MapChoice[];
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
    const [open, setOpen] = useState(false);
    // A server names the map it used as a canonical, often with `|version` after it.
    const mapName = (canonical: string | null) => {
        if (!canonical) return '–';
        const url = canonical.split('|')[0];
        return maps.find((map) => map.url === url)?.name ?? canonical;
    };
    const used = new Set([...answer.usedMaps, ...answer.matches.flatMap((found) => (found.map ? [found.map] : []))]);
    return (
        <Card>
            <CardHeader>
                <CardTitle>{answer.matches.length > 0 ? t.found(answer.matches.length, asked.code) : t.none}</CardTitle>
                <CardDescription>
                    {used.size > 0 ? `${t.fromMaps(used.size)} · ` : ''}
                    <span className="break-all font-mono text-xs">{request}</span>
                </CardDescription>
                <CardAction>
                    <CopyButton text={request} label={t.copyRequest} />
                </CardAction>
            </CardHeader>
            <CardContent className="flex flex-col gap-4">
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
                                    <TableCell className="min-w-48 whitespace-normal">
                                        {found.noMap ? t.noMap : (found.display ?? '–')}
                                    </TableCell>
                                    <TableCell className="whitespace-normal break-all">
                                        {found.systemName ?? found.system ?? '–'}
                                    </TableCell>
                                    <TableCell>
                                        {found.relationship
                                            ? (t.relationships[found.relationship] ?? found.relationship)
                                            : '–'}
                                    </TableCell>
                                    <TableCell className="whitespace-normal break-all">{mapName(found.map)}</TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                ) : null}
                {answer.message ? <p className="text-sm text-muted-foreground">{answer.message}</p> : null}
                <Collapsible open={open} onOpenChange={setOpen}>
                    <CollapsibleTrigger render={<Button variant="ghost" size="sm" />}>
                        <ChevronRightIcon
                            aria-hidden="true"
                            className={open ? 'rotate-90 transition-transform' : 'transition-transform'}
                        />
                        {t.json}
                    </CollapsibleTrigger>
                    <CollapsibleContent>
                        <pre
                            tabIndex={0}
                            aria-label={t.json}
                            className="mt-2 max-h-96 overflow-auto rounded-md bg-muted p-3 text-xs"
                        >
                            {answer.json}
                        </pre>
                    </CollapsibleContent>
                </Collapsible>
            </CardContent>
        </Card>
    );
}

/** The translate page. */
export default function Translate({ asked, systems, maps, request, result }: Readonly<Props>) {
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
            <Card>
                <CardContent>
                    <form
                        onSubmit={submit}
                        className="grid items-end gap-4 md:grid-cols-2 xl:grid-cols-[1fr_1fr_1fr_1fr_auto]"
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
