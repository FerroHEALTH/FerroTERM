// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    Alert,
    AlertDescription,
    AlertTitle,
    AppLink,
    Button,
    Card,
    CardAction,
    CardContent,
    CardDescription,
    CardHeader,
    CardTitle,
    Field,
    FieldError,
    FieldGroup,
    FieldLabel,
    Input,
    PageHeader,
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
} from '@ferrohealth/ui';
import { Head, router, useForm } from '@inertiajs/react';
import { PlusIcon, TriangleAlertIcon } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import { FailureNote } from '@/components/FailureNote';
import { Picker, Remove } from '@/components/FormControls';
import { useConsoleMessages } from '@/lang';
import { conceptMapEditHref, conceptMapHref } from '@/lib/concept-maps';
import type { FrameProps } from '@/types/global';
import type { Part } from '@/types/view';

/** One mapping of the form (`view::map_editor::RowForm`). */
type Row = {
    code: string;
    display: string;
    target: string;
    targetDisplay: string;
    relationship: string;
    comment: string;
    /** Where the row stood in the opened map, so a save finds what the form does not show of it. */
    element: number | null;
    place: number | null;
    /** What the target carries beside these fields, which a save leaves as it is. */
    carried: string[];
};

/** One group of the form (`view::map_editor::GroupForm`). */
type Group = {
    source: string;
    sourceVersion: string;
    target: string;
    targetVersion: string;
    /** Where the group stood in the opened map, null for a new one. */
    stored: number | null;
    rows: Row[];
};

/** The draft as the server opened it (`view::map_editor::MapForm`). */
type Form = {
    id: string;
    versionId: string;
    url: string;
    title: string;
    name: string;
    version: string;
    status: string;
    sourceScope: string;
    targetScope: string;
    groups: Group[];
};

/** One code system or value set a field picks from. */
type Offered = { url: string; name: string };

/** How the served FHIR version writes a mapping (`http::handlers::concept_map_editor::Spelling`). */
type Spelling = { relationships: string[] };

type Props = {
    draft: Part<Form>;
    systems: Part<Offered[]>;
    valueSets: Offered[];
    statuses: string[];
    spelling: Spelling;
    /** What a save of the stored map as it is would refuse, by the field it sits on. */
    problems?: Record<string, string> | null;
};

const EMPTY_ROW: Row = {
    code: '',
    display: '',
    target: '',
    targetDisplay: '',
    relationship: '',
    comment: '',
    element: null,
    place: null,
    carried: [],
};

/** The version a save writes: one past the version the draft was opened on, when that is a number. */
function nextVersion(versionId: string): string {
    const opened = Number.parseInt(versionId, 10);
    return Number.isSafeInteger(opened) ? String(opened + 1) : '';
}

/** The save the server refused because someone saved first: the draft stays, and the newer version is one click away. */
function Conflict({ id, version }: Readonly<{ id: string; version: string }>) {
    const t = useConsoleMessages().mapEditor;
    return (
        <Alert variant="destructive">
            <TriangleAlertIcon aria-hidden="true" />
            <AlertTitle>{t.conflict(version)}</AlertTitle>
            <AlertDescription>{t.conflictLine}</AlertDescription>
            <div className="col-start-2 mt-2 text-foreground">
                <Button variant="outline" onClick={() => router.visit(conceptMapEditHref(id))}>
                    {t.reload(version)}
                </Button>
            </div>
        </Alert>
    );
}

/** One group: its two code systems and its mappings as a table. */
function GroupCard({
    group,
    position,
    systems,
    spelling,
    errors,
    onChange,
    onRemove,
}: Readonly<{
    group: Group;
    position: number;
    systems: Offered[];
    spelling: Spelling;
    errors: Record<string, string | undefined>;
    onChange: (group: Group) => void;
    onRemove: (() => void) | null;
}>) {
    const messages = useConsoleMessages();
    const t = messages.mapEditor;
    const words = messages.conceptMap.relationships;
    const at = position - 1;
    const name = (url: string) => systems.find((system) => system.url === url)?.name ?? url;
    const items = systems.map((system) => ({ value: system.url, label: system.name }));
    const setRow = (index: number, change: Partial<Row>) =>
        onChange({ ...group, rows: group.rows.map((row, held) => (held === index ? { ...row, ...change } : row)) });
    const groupError = errors[`groups.${at}`];
    return (
        <Card>
            <CardHeader>
                <CardTitle>{t.group(position)}</CardTitle>
                <CardDescription>
                    {group.source && group.target ? t.groupLine(name(group.source), name(group.target)) : null}
                </CardDescription>
                {onRemove ? (
                    <CardAction>
                        <Remove label={t.removeGroup(position)} onClick={onRemove} />
                    </CardAction>
                ) : null}
            </CardHeader>
            <CardContent className="flex flex-col gap-4">
                <FieldGroup className="grid grid-cols-[minmax(0,1fr)] gap-4 md:grid-cols-2">
                    <Field>
                        <FieldLabel htmlFor={`source-${at}`}>{t.sourceSystem}</FieldLabel>
                        <Picker
                            id={`source-${at}`}
                            value={group.source}
                            items={items}
                            none={t.noSystem}
                            onChange={(source) => onChange({ ...group, source })}
                        />
                    </Field>
                    <Field>
                        <FieldLabel htmlFor={`target-${at}`}>{t.targetSystem}</FieldLabel>
                        <Picker
                            id={`target-${at}`}
                            value={group.target}
                            items={items}
                            none={t.noSystem}
                            onChange={(target) => onChange({ ...group, target })}
                        />
                    </Field>
                </FieldGroup>
                {groupError ? (
                    <p role="alert" className="text-sm text-destructive">
                        {t.groupErrors[groupError] ?? groupError}
                    </p>
                ) : null}
                {group.rows.length === 0 ? (
                    <p className="text-sm text-muted-foreground">{t.noRows}</p>
                ) : (
                    <Table>
                        <TableCaption className="sr-only">{t.caption(position)}</TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead>{t.sourceCode}</TableHead>
                                <TableHead>{t.targetCode}</TableHead>
                                <TableHead>{t.relationship}</TableHead>
                                <TableHead>{t.comment}</TableHead>
                                <TableHead>
                                    <span className="sr-only">{t.remove}</span>
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {group.rows.map((row, index) => {
                                const error = errors[`groups.${at}.rows.${index}`];
                                const line = index + 1;
                                return (
                                    <TableRow key={index} data-invalid={error ? true : undefined}>
                                        <TableCell className="align-top">
                                            <div className="flex min-w-40 flex-col gap-1">
                                                <Input
                                                    aria-label={t.field(t.sourceCode, line)}
                                                    value={row.code}
                                                    onChange={(event) => setRow(index, { code: event.target.value })}
                                                />
                                                <Input
                                                    aria-label={t.field(t.sourceDisplay, line)}
                                                    placeholder={t.sourceDisplay}
                                                    value={row.display}
                                                    onChange={(event) => setRow(index, { display: event.target.value })}
                                                />
                                            </div>
                                        </TableCell>
                                        <TableCell className="align-top">
                                            <div className="flex min-w-40 flex-col gap-1">
                                                <Input
                                                    aria-label={t.field(t.targetCode, line)}
                                                    value={row.target}
                                                    onChange={(event) => setRow(index, { target: event.target.value })}
                                                />
                                                <Input
                                                    aria-label={t.field(t.targetDisplay, line)}
                                                    placeholder={t.targetDisplay}
                                                    value={row.targetDisplay}
                                                    onChange={(event) =>
                                                        setRow(index, { targetDisplay: event.target.value })
                                                    }
                                                />
                                                {row.carried.map((rule) => (
                                                    <p
                                                        key={rule}
                                                        className="text-xs text-muted-foreground wrap-anywhere"
                                                    >
                                                        {t.carried(rule)}
                                                    </p>
                                                ))}
                                            </div>
                                        </TableCell>
                                        <TableCell className="min-w-44 align-top">
                                            <Picker
                                                label={t.field(t.relationship, line)}
                                                value={row.relationship}
                                                items={spelling.relationships.map((code) => ({
                                                    value: code,
                                                    label: words[code] ?? code,
                                                }))}
                                                none={t.noRelationship}
                                                onChange={(relationship) => setRow(index, { relationship })}
                                            />
                                            {error ? (
                                                <p role="alert" className="pt-1 text-sm text-destructive">
                                                    {t.rowErrors[error] ?? error}
                                                </p>
                                            ) : null}
                                        </TableCell>
                                        <TableCell className="align-top">
                                            <Input
                                                className="min-w-40"
                                                aria-label={t.field(t.comment, line)}
                                                value={row.comment}
                                                onChange={(event) => setRow(index, { comment: event.target.value })}
                                            />
                                        </TableCell>
                                        <TableCell className="align-top">
                                            <Remove
                                                label={t.removeRow(row.code)}
                                                onClick={() =>
                                                    onChange({
                                                        ...group,
                                                        rows: group.rows.filter((_, held) => held !== index),
                                                    })
                                                }
                                            />
                                        </TableCell>
                                    </TableRow>
                                );
                            })}
                        </TableBody>
                    </Table>
                )}
                <div>
                    <Button
                        type="button"
                        variant="outline"
                        onClick={() => onChange({ ...group, rows: [...group.rows, EMPTY_ROW] })}
                    >
                        <PlusIcon aria-hidden="true" />
                        {t.addMapping}
                    </Button>
                </div>
            </CardContent>
        </Card>
    );
}

/** The editor over one draft. */
function Editor({
    draft,
    systems,
    valueSets,
    statuses,
    spelling,
    found,
}: Readonly<{
    draft: Form;
    systems: Offered[];
    valueSets: Offered[];
    statuses: string[];
    spelling: Spelling;
    found: Record<string, string>;
}>) {
    const messages = useConsoleMessages();
    const t = messages.mapEditor;
    const statusNames = messages.valueSets.statuses;
    const form = useForm<Form>(draft);
    // What the stored map needs is marked before anything is typed, on the rows it was found on.
    const opening = !form.isDirty && Object.keys(form.errors).length === 0;
    const errors = (opening ? found : form.errors) as Record<string, string | undefined>;
    const conflict = 'conflict' in errors ? (errors.conflict ?? '') : null;
    // A form shows its errors once a field is left or the form is sent, never on the empty form it opens with.
    const [sent, setSent] = useState(false);
    const [urlLeft, setUrlLeft] = useState(false);
    const urlMissing = errors.url !== undefined || ((sent || urlLeft) && form.data.url.trim() === '');
    const placed = Object.keys(errors).filter((key) => key !== 'url' && key !== 'save' && key !== 'conflict');
    const problems = placed.length + (urlMissing ? 1 : 0);
    const stored = draft.id !== '';
    const next = nextVersion(draft.versionId);
    const scopes = valueSets.map((offered) => ({ value: offered.url, label: offered.name }));
    const submit = (event: FormEvent) => {
        event.preventDefault();
        if (stored) form.put('/concept-map', { preserveScroll: true });
        else form.post('/concept-map', { preserveScroll: true });
    };
    const setGroup = (at: number, group: Group) =>
        form.setData(
            'groups',
            form.data.groups.map((held, index) => (index === at ? group : held)),
        );
    const scopeError = errors.sourceScope ?? errors.targetScope;
    return (
        <form onSubmit={submit} className="flex flex-col gap-4">
            {conflict === null ? null : <Conflict id={draft.id} version={conflict} />}
            {opening && Object.keys(found).length > 0 ? (
                <Alert>
                    <TriangleAlertIcon aria-hidden="true" />
                    <AlertTitle>{t.needs}</AlertTitle>
                    <AlertDescription>{t.needsLine}</AlertDescription>
                </Alert>
            ) : null}
            {errors.save ? (
                <Alert variant="destructive">
                    <TriangleAlertIcon aria-hidden="true" />
                    <AlertTitle>{t.refused(errors.save)}</AlertTitle>
                </Alert>
            ) : null}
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
                            <Picker
                                id="status"
                                value={form.data.status}
                                items={statuses.map((code) => ({ value: code, label: statusNames[code] ?? code }))}
                                onChange={(status) => form.setData('status', status)}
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
                        <Field data-invalid={errors.sourceScope ? true : undefined}>
                            <FieldLabel htmlFor="sourceScope">{t.sourceScope}</FieldLabel>
                            <Picker
                                id="sourceScope"
                                value={form.data.sourceScope}
                                items={scopes}
                                none={t.noScope}
                                onChange={(scope) => form.setData('sourceScope', scope)}
                            />
                        </Field>
                        <Field data-invalid={errors.targetScope ? true : undefined}>
                            <FieldLabel htmlFor="targetScope">{t.targetScope}</FieldLabel>
                            <Picker
                                id="targetScope"
                                value={form.data.targetScope}
                                items={scopes}
                                none={t.noScope}
                                onChange={(scope) => form.setData('targetScope', scope)}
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
                    {scopeError ? <p className="pt-3 text-sm text-destructive">{t.scopeIsCodeSystem}</p> : null}
                </CardContent>
            </Card>
            {form.data.groups.map((group, index) => (
                <GroupCard
                    key={index}
                    group={group}
                    position={index + 1}
                    systems={systems}
                    spelling={spelling}
                    errors={errors}
                    onChange={(changed) => setGroup(index, changed)}
                    onRemove={
                        form.data.groups.length > 1
                            ? () =>
                                  form.setData(
                                      'groups',
                                      form.data.groups.filter((_, held) => held !== index),
                                  )
                            : null
                    }
                />
            ))}
            <div>
                <Button
                    type="button"
                    variant="outline"
                    onClick={() =>
                        form.setData('groups', [
                            ...form.data.groups,
                            {
                                source: '',
                                sourceVersion: '',
                                target: '',
                                targetVersion: '',
                                stored: null,
                                rows: [EMPTY_ROW],
                            },
                        ])
                    }
                >
                    <PlusIcon aria-hidden="true" />
                    {t.addGroup}
                </Button>
            </div>
            <div className="flex flex-wrap items-center gap-3 border-t pt-4">
                <Button type="submit" disabled={form.processing} onClick={() => setSent(true)}>
                    {stored ? t.save(next) : t.create}
                </Button>
                <Button
                    variant="outline"
                    render={<AppLink href={stored ? conceptMapHref(draft.id) : '/concept-maps'} />}
                    nativeButton={false}
                >
                    {t.cancel}
                </Button>
                {problems > 0 ? <span className="text-sm text-destructive">{t.errors(problems)}</span> : null}
            </div>
        </form>
    );
}

/** The concept map editor. */
export default function Edit({ draft, systems, valueSets, statuses, spelling, problems }: Readonly<Props>) {
    const t = useConsoleMessages().mapEditor;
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
                <Editor
                    draft={draft.value}
                    systems={systems.value}
                    valueSets={valueSets}
                    statuses={statuses}
                    spelling={spelling}
                    found={problems ?? {}}
                />
            )}
        </>
    );
}

Edit.layout = ({ draft }: Props): FrameProps => {
    const opened = draft.state === 'ready' ? draft.value : null;
    if (!opened || opened.id === '') return { crumbs: [{ nav: 'conceptMaps', href: '/concept-maps' }] };
    return {
        crumbs: [
            { nav: 'conceptMaps', href: '/concept-maps' },
            { title: opened.title || opened.name || opened.id, href: conceptMapHref(opened.id) },
        ],
    };
};
