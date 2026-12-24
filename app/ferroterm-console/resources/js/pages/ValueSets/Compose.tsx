// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AlertTitle,
    AlertDescription,
    Alert,
    AppLink,
    Button,
    Card,
    CardAction,
    CardContent,
    CardDescription,
    CardHeader,
    CardTitle,
    EmptyState,
    Field,
    FieldError,
    FieldGroup,
    FieldLabel,
    Input,
    PageHeader,
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
    Spinner,
} from '@ferrohealth/ui';
import { Head, router, useForm } from '@inertiajs/react';
import { ListIcon, PlayIcon, PlusIcon, TriangleAlertIcon } from 'lucide-react';
import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';

import { ClauseEditor, type ClauseForm, type ComposeSystem, type Offered } from '@/components/ClauseEditor';
import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { valueSetEditHref, valueSetHref } from '@/lib/value-sets';
import type { FrameProps } from '@/types/global';
import type { Part } from '@/types/view';

/** The draft as the server opened it (`view::composer::ComposerForm`). */
type Form = {
    id: string;
    versionId: string;
    url: string;
    name: string;
    title: string;
    version: string;
    status: string;
    publisher: string;
    inactive: boolean | null;
    clauses: ClauseForm[];
};

/** One page the preview answered (`view::composer::PreviewPage`). */
type PreviewPage = {
    total: number | null;
    offset: number;
    unclosed: boolean;
    rows: { key: string; code: string; display: string | null; systemName: string }[];
};

/** What one run of the preview answered (`http::handlers::value_set_editor::Previewed`). */
type Previewed = { broken: { clause: number; constraint: string }[]; expansion: Part<PreviewPage> | null };

type Props = { draft: Part<Form>; systems: Part<ComposeSystem[]>; valueSets: Offered[]; statuses: string[] };

/** How many codes one page of the preview lists, as the server pages it. */
const PREVIEW_ROWS = 20;

/** How long the preview waits after the last change before it runs. */
const PREVIEW_DELAY_MS = 700;

/** The version a save writes: one past the version the draft was opened on, when that is a number. */
function nextVersion(versionId: string): string {
    const opened = Number.parseInt(versionId, 10);
    return Number.isSafeInteger(opened) ? String(opened + 1) : '';
}

/** Runs the preview of `form` at `offset` on the console's server. */
async function runPreview(form: Form, offset: number): Promise<Previewed | null> {
    const token = document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content ?? '';
    const answer = await fetch(`/value-set/preview?offset=${offset}`, {
        method: 'POST',
        credentials: 'same-origin',
        cache: 'no-store',
        headers: { 'content-type': 'application/json', accept: 'application/json', 'x-csrf-token': token },
        body: JSON.stringify(form),
    });
    return answer.ok ? ((await answer.json()) as Previewed) : null;
}

/** The preview beside the form: a page of the codes the unsaved draft selects. */
function PreviewCard({
    previewed,
    running,
    offset,
    onRun,
}: Readonly<{
    previewed: Previewed | null | undefined;
    running: boolean;
    offset: number;
    onRun: (offset: number) => void;
}>) {
    const t = useConsoleMessages().composer;
    const page = previewed?.expansion?.state === 'ready' ? previewed.expansion.value : null;
    const pages = page?.total ? Math.max(1, Math.ceil(page.total / PREVIEW_ROWS)) : 1;
    const at = Math.floor(offset / PREVIEW_ROWS) + 1;
    let body;
    if (previewed === undefined) body = <p className="text-sm text-muted-foreground">{t.previewIdle}</p>;
    else if (previewed === null) body = <p className="text-sm text-destructive">{t.previewFailed}</p>;
    else if (previewed.broken.length > 0) body = <p className="text-sm text-muted-foreground">{t.previewBroken}</p>;
    else if (previewed.expansion === null) body = <p className="text-sm text-muted-foreground">{t.needsInclude}</p>;
    else if (previewed.expansion.state === 'failed') body = <FailureNote failure={previewed.expansion.failure} />;
    else if (previewed.expansion.value.rows.length === 0)
        body = <EmptyState icon={<ListIcon aria-hidden="true" />} title={t.previewEmpty} />;
    else
        body = (
            <ul className="flex flex-col divide-y text-sm">
                {previewed.expansion.value.rows.map((row) => (
                    <li key={row.key} className="flex flex-col py-1.5">
                        <span>{row.display ?? row.code}</span>
                        <span className="text-xs text-muted-foreground">
                            <code>{row.code}</code> · {row.systemName}
                        </span>
                    </li>
                ))}
            </ul>
        );
    return (
        <Card
            className="lg:sticky lg:top-4"
            role="region"
            aria-label={t.preview}
            aria-busy={running}
            data-state={previewed === undefined ? 'idle' : running ? 'running' : 'done'}
        >
            <CardHeader>
                <CardTitle>{t.preview}</CardTitle>
                <CardDescription>{t.notSaved(page?.total ?? null)}</CardDescription>
                <CardAction>
                    <Button type="button" variant="outline" size="sm" onClick={() => onRun(offset)} disabled={running}>
                        {running ? <Spinner /> : <PlayIcon aria-hidden="true" />}
                        {t.run}
                    </Button>
                </CardAction>
            </CardHeader>
            <CardContent className="flex flex-col gap-3" aria-live="polite">
                {body}
                {page?.unclosed ? <p className="text-sm text-muted-foreground">{t.unclosed}</p> : null}
                {page && pages > 1 ? (
                    <div className="flex items-center gap-2 text-sm">
                        <span className="font-medium">{t.previewPage(at, pages)}</span>
                        <span className="ml-auto flex gap-1">
                            <Button
                                type="button"
                                variant="outline"
                                size="icon-sm"
                                aria-label={t.previous}
                                disabled={at <= 1}
                                onClick={() => onRun(Math.max(0, offset - PREVIEW_ROWS))}
                            >
                                ‹
                            </Button>
                            <Button
                                type="button"
                                variant="outline"
                                size="icon-sm"
                                aria-label={t.next}
                                disabled={at >= pages}
                                onClick={() => onRun(offset + PREVIEW_ROWS)}
                            >
                                ›
                            </Button>
                        </span>
                    </div>
                ) : null}
            </CardContent>
        </Card>
    );
}

/** The save the server refused because someone saved first: the draft stays, and the newer version is one click away. */
function Conflict({ id, version }: Readonly<{ id: string; version: string }>) {
    const t = useConsoleMessages().composer;
    return (
        <Alert variant="destructive">
            <TriangleAlertIcon aria-hidden="true" />
            <AlertTitle>{t.conflict(version)}</AlertTitle>
            <AlertDescription>{t.conflictLine}</AlertDescription>
            <div className="col-start-2 mt-2 text-foreground">
                <Button variant="outline" onClick={() => router.visit(valueSetEditHref(id))}>
                    {t.reload(version)}
                </Button>
            </div>
        </Alert>
    );
}

/** The composer over one draft. */
function Composer({
    draft,
    systems,
    valueSets,
    statuses,
}: Readonly<{ draft: Form; systems: ComposeSystem[]; valueSets: Offered[]; statuses: string[] }>) {
    const messages = useConsoleMessages();
    const t = messages.composer;
    const statusNames = messages.valueSets.statuses;
    const form = useForm<Form>(draft);
    const errors = form.errors as Record<string, string | undefined>;
    const conflict = 'conflict' in errors ? (errors.conflict ?? '') : null;
    const [previewed, setPreviewed] = useState<Previewed | null | undefined>(undefined);
    const [running, setRunning] = useState(false);
    const [offset, setOffset] = useState(0);
    // A form shows its errors once a field is left or the form is sent, never on the empty form it opens with.
    const [sent, setSent] = useState(false);
    const [urlLeft, setUrlLeft] = useState(false);
    const [edited, setEdited] = useState<ReadonlySet<number>>(new Set());
    const asked = useRef(0);
    const run = useCallback(async (data: Form, at: number) => {
        const mine = ++asked.current;
        setRunning(true);
        setOffset(at);
        const answer = await runPreview(data, at).catch(() => null);
        if (mine === asked.current) {
            setPreviewed(answer);
            setRunning(false);
        }
    }, []);
    useEffect(() => {
        const timer = setTimeout(() => void run(form.data, 0), PREVIEW_DELAY_MS);
        return () => clearTimeout(timer);
    }, [form.data, run]);
    const brokenAt = new Map<number, string>();
    for (const found of previewed?.broken ?? [])
        if (sent || edited.has(found.clause)) brokenAt.set(found.clause, found.constraint);
    for (const [key, message] of Object.entries(errors)) {
        const match = /^clauses\.(\d+)$/.exec(key);
        if (match && message && !brokenAt.has(Number(match[1]))) brokenAt.set(Number(match[1]), message);
    }
    const includes = form.data.clauses.filter((clause) => clause.included).length;
    const urlMissing = errors.url !== undefined || ((sent || urlLeft) && form.data.url.trim() === '');
    const includeMissing = sent && includes === 0;
    const problems = brokenAt.size + (urlMissing ? 1 : 0) + (includeMissing ? 1 : 0);
    const next = nextVersion(draft.versionId);
    const stored = draft.id !== '';
    const submit = (event: FormEvent) => {
        event.preventDefault();
        if (stored) form.put('/value-set', { preserveScroll: true });
        else form.post('/value-set', { preserveScroll: true });
    };
    const setClause = (at: number, clause: ClauseForm) => {
        setEdited((held) => new Set(held).add(at));
        form.setData(
            'clauses',
            form.data.clauses.map((held, index) => (index === at ? clause : held)),
        );
    };
    const removeClause = (at: number) => {
        setEdited(
            (held) =>
                new Set([...held].filter((index) => index !== at).map((index) => (index > at ? index - 1 : index))),
        );
        form.setData(
            'clauses',
            form.data.clauses.filter((_, index) => index !== at),
        );
    };
    const addClause = (included: boolean, change: Partial<ClauseForm> = {}) =>
        form.setData('clauses', [
            ...form.data.clauses,
            { included, system: '', version: '', valueSets: [], concepts: [], filters: [], stored: null, ...change },
        ]);
    const side = (included: boolean) => {
        let position = 0;
        return form.data.clauses.flatMap((clause, index) => {
            if (clause.included !== included) return [];
            position += 1;
            return [
                <ClauseEditor
                    key={index}
                    clause={clause}
                    position={position}
                    systems={systems}
                    valueSets={valueSets}
                    broken={brokenAt.get(index)}
                    onChange={(changed) => setClause(index, changed)}
                    onRemove={() => removeClause(index)}
                />,
            ];
        });
    };
    const excludes = side(false);
    return (
        <form onSubmit={submit} className="flex flex-col gap-4">
            {conflict === null ? null : <Conflict id={draft.id} version={conflict} />}
            {errors.save ? (
                <Alert variant="destructive">
                    <TriangleAlertIcon aria-hidden="true" />
                    <AlertTitle>{t.refused(errors.save)}</AlertTitle>
                </Alert>
            ) : null}
            <div className="grid grid-cols-[minmax(0,1fr)] items-start gap-4 lg:grid-cols-[minmax(0,1fr)_22rem]">
                <div className="flex flex-col gap-4">
                    <Card>
                        <CardHeader>
                            <CardTitle>{t.details}</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <FieldGroup className="grid gap-4 md:grid-cols-2">
                                <Field>
                                    <FieldLabel htmlFor="title">{t.name}</FieldLabel>
                                    <Input
                                        id="title"
                                        value={form.data.title}
                                        onChange={(event) => form.setData('title', event.target.value)}
                                    />
                                </Field>
                                <Field data-invalid={urlMissing ? true : undefined}>
                                    <FieldLabel htmlFor="url">{t.canonical}</FieldLabel>
                                    <Input
                                        id="url"
                                        required
                                        aria-invalid={urlMissing ? true : undefined}
                                        value={form.data.url}
                                        onBlur={() => setUrlLeft(true)}
                                        onChange={(event) => form.setData('url', event.target.value)}
                                    />
                                    {urlMissing ? (
                                        <FieldError>
                                            {errors.url === 'taken' ? messages.editor.canonicalTaken : t.required}
                                        </FieldError>
                                    ) : null}
                                </Field>
                                <Field>
                                    <FieldLabel htmlFor="status">{t.status}</FieldLabel>
                                    <Select
                                        items={statuses.map((code) => ({
                                            value: code,
                                            label: statusNames[code] ?? code,
                                        }))}
                                        value={form.data.status}
                                        onValueChange={(value: string | null) => value && form.setData('status', value)}
                                    >
                                        <SelectTrigger id="status" className="w-full">
                                            <SelectValue />
                                        </SelectTrigger>
                                        <SelectContent>
                                            {statuses.map((code) => (
                                                <SelectItem key={code} value={code}>
                                                    {statusNames[code] ?? code}
                                                </SelectItem>
                                            ))}
                                        </SelectContent>
                                    </Select>
                                </Field>
                                <Field>
                                    <FieldLabel htmlFor="publisher">{t.publisher}</FieldLabel>
                                    <Input
                                        id="publisher"
                                        value={form.data.publisher}
                                        onChange={(event) => form.setData('publisher', event.target.value)}
                                    />
                                </Field>
                                <Field>
                                    <FieldLabel htmlFor="name">{t.computerName}</FieldLabel>
                                    <Input
                                        id="name"
                                        value={form.data.name}
                                        onChange={(event) => form.setData('name', event.target.value)}
                                    />
                                </Field>
                                <Field>
                                    <FieldLabel htmlFor="version">{t.businessVersion}</FieldLabel>
                                    <Input
                                        id="version"
                                        value={form.data.version}
                                        onChange={(event) => form.setData('version', event.target.value)}
                                    />
                                </Field>
                            </FieldGroup>
                        </CardContent>
                    </Card>
                    <Card>
                        <CardHeader>
                            <CardTitle>{t.include}</CardTitle>
                            <CardDescription>{t.includeLine}</CardDescription>
                        </CardHeader>
                        <CardContent className="flex flex-col gap-3">
                            {side(true)}
                            {includeMissing ? <p className="text-sm text-destructive">{t.needsInclude}</p> : null}
                        </CardContent>
                    </Card>
                    {excludes.length > 0 ? (
                        <Card>
                            <CardHeader>
                                <CardTitle>{t.exclude}</CardTitle>
                                <CardDescription>{t.excludeLine}</CardDescription>
                            </CardHeader>
                            <CardContent className="flex flex-col gap-3">{excludes}</CardContent>
                        </Card>
                    ) : null}
                    <div className="flex flex-wrap gap-2">
                        <Button type="button" variant="outline" onClick={() => addClause(true)}>
                            <PlusIcon aria-hidden="true" />
                            {t.addInclude}
                        </Button>
                        <Button type="button" variant="outline" onClick={() => addClause(false)}>
                            <PlusIcon aria-hidden="true" />
                            {t.addExclude}
                        </Button>
                        <Button
                            type="button"
                            variant="outline"
                            onClick={() => addClause(true, { valueSets: [valueSets[0]?.url ?? ''] })}
                            disabled={valueSets.length === 0}
                        >
                            <PlusIcon aria-hidden="true" />
                            {t.includeValueSet}
                        </Button>
                    </div>
                </div>
                <PreviewCard
                    previewed={previewed}
                    running={running}
                    offset={offset}
                    onRun={(at) => void run(form.data, at)}
                />
            </div>
            <div className="flex flex-wrap items-center gap-3 border-t pt-4">
                <Button type="submit" disabled={form.processing} onClick={() => setSent(true)}>
                    {stored ? t.save(next) : t.create}
                </Button>
                <Button
                    variant="outline"
                    render={<AppLink href={stored ? valueSetHref(draft.id) : '/value-sets'} />}
                    nativeButton={false}
                >
                    {t.cancel}
                </Button>
                {problems > 0 ? <span className="text-sm text-destructive">{t.errors(problems)}</span> : null}
            </div>
        </form>
    );
}

/** The value set composer. */
export default function Compose({ draft, systems, valueSets, statuses }: Readonly<Props>) {
    const t = useConsoleMessages().composer;
    const opened = draft.state === 'ready' ? draft.value : null;
    const stored = opened !== null && opened.id !== '';
    const name = opened ? opened.title || opened.name || opened.url || opened.id : '';
    const title = stored ? t.title(name) : t.newTitle;
    return (
        <>
            <Head title={title} />
            <PageHeader
                title={title}
                description={stored ? t.description(nextVersion(opened.versionId)) : t.newDescription}
            />
            {draft.state === 'failed' ? (
                <FailureNote failure={draft.failure} />
            ) : systems.state === 'failed' ? (
                <FailureNote failure={systems.failure} />
            ) : (
                <Composer draft={draft.value} systems={systems.value} valueSets={valueSets} statuses={statuses} />
            )}
        </>
    );
}

Compose.layout = ({ draft }: Props): FrameProps => {
    const opened = draft.state === 'ready' ? draft.value : null;
    if (!opened || opened.id === '') return { crumbs: [{ nav: 'valueSets', href: '/value-sets' }] };
    return {
        crumbs: [
            { nav: 'valueSets', href: '/value-sets' },
            { title: opened.title || opened.name || opened.id, href: valueSetHref(opened.id) },
        ],
    };
};
