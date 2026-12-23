// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AlertTitle,
    AlertDescription,
    Alert,
    AppLink,
    Button,
    Card,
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
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
    Switch,
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
} from '@ferrohealth/ui';
import { Head, router, useForm } from '@inertiajs/react';
import { PlusIcon, TriangleAlertIcon, XIcon } from 'lucide-react';
import type { FormEvent } from 'react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { codeSystemEditHref, codeSystemHref } from '@/lib/code-systems';
import type { FrameProps } from '@/types/global';
import type { Part } from '@/types/view';

type PropertyRow = { code: string; type: string; saved: boolean };
type ConceptRow = { code: string; display: string; definition: string; lifecycle: string; saved: boolean };

/** The draft as the server opened it (`http::handlers::code_system_editor::EditorDraft`). */
type Draft = {
    id: string;
    versionId: string;
    url: string;
    version: string;
    title: string;
    name: string;
    status: string;
    content: string;
    caseSensitive: boolean;
    properties: Omit<PropertyRow, 'saved'>[];
    concepts: Omit<ConceptRow, 'saved'>[];
};

type Props = { url: string; draft: Part<Draft>; lifecycles: string[] };

const STATUSES = ['draft', 'active', 'retired', 'unknown'] as const;
const CONTENTS = ['not-present', 'example', 'fragment', 'complete', 'supplement'] as const;
const PROPERTY_TYPES = ['code', 'Coding', 'string', 'integer', 'boolean', 'dateTime', 'decimal'] as const;

/** The version a save writes: one past the version the draft was opened on, when that is a number. */
function nextVersion(versionId: string): string {
    const opened = Number.parseInt(versionId, 10);
    return Number.isSafeInteger(opened) ? String(opened + 1) : '';
}

/** A select over a closed set of codes, each named by `label`. */
function CodeSelect({
    id,
    value,
    codes,
    label,
    onChange,
    ariaLabel,
}: Readonly<{
    id?: string;
    value: string;
    codes: readonly string[];
    label: (code: string) => string;
    onChange: (value: string) => void;
    ariaLabel?: string;
}>) {
    const items = codes.map((code) => ({ value: code, label: label(code) }));
    return (
        <Select items={items} value={value} onValueChange={(next: string | null) => next && onChange(next)}>
            <SelectTrigger id={id} aria-label={ariaLabel} className="w-full">
                <SelectValue />
            </SelectTrigger>
            <SelectContent>
                {items.map((item) => (
                    <SelectItem key={item.value} value={item.value}>
                        {item.label}
                    </SelectItem>
                ))}
            </SelectContent>
        </Select>
    );
}

/** The save the server refused because someone saved first: the draft stays, and the newer version is one click away. */
function Conflict({ url, version }: Readonly<{ url: string; version: string }>) {
    const t = useConsoleMessages().editor;
    return (
        <Alert variant="destructive">
            <TriangleAlertIcon aria-hidden="true" />
            <AlertTitle>{t.conflict(version)}</AlertTitle>
            <AlertDescription>{t.conflictLine}</AlertDescription>
            <div className="col-start-2 mt-2 text-foreground">
                <Button variant="outline" onClick={() => router.visit(codeSystemEditHref(url))}>
                    {t.reload(version)}
                </Button>
            </div>
        </Alert>
    );
}

/** The editor of a code system the server stores. */
function Editor({ draft, lifecycles }: Readonly<{ draft: Draft; lifecycles: string[] }>) {
    const t = useConsoleMessages().editor;
    const contents = useConsoleMessages().codeSystems.contents;
    const form = useForm({
        id: draft.id,
        versionId: draft.versionId,
        url: draft.url,
        version: draft.version,
        title: draft.title,
        name: draft.name,
        status: draft.status,
        content: draft.content,
        caseSensitive: draft.caseSensitive,
        properties: draft.properties.map((property) => ({ ...property, saved: true })) as PropertyRow[],
        concepts: draft.concepts.map((concept) => ({ ...concept, saved: true })) as ConceptRow[],
    });
    const errors = form.errors as Record<string, string | undefined>;
    const conflict = 'conflict' in errors ? (errors.conflict ?? '') : null;
    const stored = draft.id !== '';
    const next = nextVersion(draft.versionId);
    const submit = (event: FormEvent) => {
        event.preventDefault();
        form.transform((data) => ({
            ...data,
            properties: data.properties.map(({ code, type }) => ({ code, type })),
            concepts: data.concepts.map(({ code, display, definition, lifecycle }) => ({
                code,
                display,
                definition,
                lifecycle,
            })),
        }));
        if (stored) form.put('/code-system', { preserveScroll: true });
        else form.post('/code-system', { preserveScroll: true });
    };
    const setConcept = (index: number, change: Partial<ConceptRow>) =>
        form.setData(
            'concepts',
            form.data.concepts.map((concept, at) => (at === index ? { ...concept, ...change } : concept)),
        );
    const setProperty = (index: number, change: Partial<PropertyRow>) =>
        form.setData(
            'properties',
            form.data.properties.map((property, at) => (at === index ? { ...property, ...change } : property)),
        );
    return (
        <form onSubmit={submit} className="flex flex-col gap-4">
            {conflict === null ? null : <Conflict url={draft.url} version={conflict} />}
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
                        <Field>
                            <FieldLabel htmlFor="name">{t.computerName}</FieldLabel>
                            <Input
                                id="name"
                                value={form.data.name}
                                onChange={(event) => form.setData('name', event.target.value)}
                            />
                        </Field>
                        <Field data-invalid={errors.url ? true : undefined}>
                            <FieldLabel htmlFor="url">{t.canonical}</FieldLabel>
                            <Input
                                id="url"
                                required
                                aria-invalid={errors.url ? true : undefined}
                                value={form.data.url}
                                onChange={(event) => form.setData('url', event.target.value)}
                            />
                            {errors.url ? (
                                <FieldError>{errors.url === 'taken' ? t.canonicalTaken : t.required}</FieldError>
                            ) : null}
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="version">{t.businessVersion}</FieldLabel>
                            <Input
                                id="version"
                                value={form.data.version}
                                onChange={(event) => form.setData('version', event.target.value)}
                            />
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="status">{t.status}</FieldLabel>
                            <CodeSelect
                                id="status"
                                value={form.data.status}
                                codes={STATUSES}
                                label={(code) => t.statuses[code] ?? code}
                                onChange={(value) => form.setData('status', value)}
                            />
                        </Field>
                        <Field>
                            <FieldLabel htmlFor="content">{t.content}</FieldLabel>
                            <CodeSelect
                                id="content"
                                value={form.data.content}
                                codes={CONTENTS}
                                label={(code) => contents[code] ?? code}
                                onChange={(value) => form.setData('content', value)}
                            />
                        </Field>
                        <Field orientation="horizontal">
                            <Switch
                                id="caseSensitive"
                                checked={form.data.caseSensitive}
                                onCheckedChange={(checked: boolean) => form.setData('caseSensitive', checked)}
                            />
                            <FieldLabel htmlFor="caseSensitive">{t.caseSensitive}</FieldLabel>
                        </Field>
                    </FieldGroup>
                </CardContent>
            </Card>
            <Card>
                <CardHeader>
                    <CardTitle>{t.concepts}</CardTitle>
                    <CardDescription>
                        {t.conceptCount(form.data.concepts.length)}. {stored ? t.keptNote : t.newNote}
                    </CardDescription>
                </CardHeader>
                <CardContent className="flex flex-col gap-3">
                    <Table>
                        <TableCaption className="sr-only">{t.concepts}</TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead>{t.code}</TableHead>
                                <TableHead>{t.display}</TableHead>
                                <TableHead>{t.definition}</TableHead>
                                <TableHead>{t.lifecycle}</TableHead>
                                <TableHead>
                                    <span className="sr-only">{t.remove}</span>
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {form.data.concepts.map((concept, index) => (
                                <TableRow key={concept.saved ? concept.code : `new-${index}`}>
                                    <TableCell className="min-w-32">
                                        {concept.saved ? (
                                            <code className="text-xs">{concept.code}</code>
                                        ) : (
                                            <>
                                                <Input
                                                    aria-label={t.code}
                                                    required
                                                    aria-invalid={errors[`concepts.${index}.code`] ? true : undefined}
                                                    value={concept.code}
                                                    onChange={(event) =>
                                                        setConcept(index, { code: event.target.value })
                                                    }
                                                    className="font-mono"
                                                />
                                                {errors[`concepts.${index}.code`] === 'twice' ? (
                                                    <FieldError>{t.codeTwice}</FieldError>
                                                ) : null}
                                            </>
                                        )}
                                    </TableCell>
                                    <TableCell className="min-w-48">
                                        <Input
                                            aria-label={`${t.display} ${concept.code}`}
                                            value={concept.display}
                                            onChange={(event) => setConcept(index, { display: event.target.value })}
                                        />
                                    </TableCell>
                                    <TableCell className="min-w-48">
                                        <Input
                                            aria-label={`${t.definition} ${concept.code}`}
                                            value={concept.definition}
                                            onChange={(event) => setConcept(index, { definition: event.target.value })}
                                        />
                                    </TableCell>
                                    <TableCell className="min-w-36">
                                        <CodeSelect
                                            ariaLabel={`${t.lifecycle} ${concept.code}`}
                                            value={concept.lifecycle}
                                            codes={lifecycles}
                                            label={(code) => t.lifecycles[code] ?? code}
                                            onChange={(value) => setConcept(index, { lifecycle: value })}
                                        />
                                    </TableCell>
                                    <TableCell oneLine>
                                        {concept.saved ? null : (
                                            <Button
                                                type="button"
                                                variant="ghost"
                                                size="icon-sm"
                                                aria-label={t.remove}
                                                onClick={() =>
                                                    form.setData(
                                                        'concepts',
                                                        form.data.concepts.filter((_, at) => at !== index),
                                                    )
                                                }
                                            >
                                                <XIcon aria-hidden="true" />
                                            </Button>
                                        )}
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                    <Button
                        type="button"
                        variant="outline"
                        className="self-start"
                        onClick={() =>
                            form.setData('concepts', [
                                ...form.data.concepts,
                                { code: '', display: '', definition: '', lifecycle: 'active', saved: false },
                            ])
                        }
                    >
                        <PlusIcon data-icon="inline-start" aria-hidden="true" />
                        {t.addConcept}
                    </Button>
                </CardContent>
            </Card>
            <Card>
                <CardHeader>
                    <CardTitle>{t.properties}</CardTitle>
                </CardHeader>
                <CardContent className="flex flex-col gap-3">
                    <Table>
                        <TableCaption className="sr-only">{t.properties}</TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead>{t.code}</TableHead>
                                <TableHead>{t.type}</TableHead>
                                <TableHead>
                                    <span className="sr-only">{t.removeProperty}</span>
                                </TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {form.data.properties.map((property, index) => (
                                <TableRow key={property.saved ? property.code : `new-${index}`}>
                                    <TableCell className="min-w-40">
                                        <Input
                                            aria-label={t.code}
                                            required
                                            value={property.code}
                                            readOnly={property.saved}
                                            onChange={(event) => setProperty(index, { code: event.target.value })}
                                            className="font-mono"
                                        />
                                    </TableCell>
                                    <TableCell className="min-w-36">
                                        <CodeSelect
                                            ariaLabel={`${t.type} ${property.code}`}
                                            value={property.type}
                                            codes={PROPERTY_TYPES}
                                            label={(code) => code}
                                            onChange={(value) => setProperty(index, { type: value })}
                                        />
                                    </TableCell>
                                    <TableCell oneLine>
                                        {property.saved ? null : (
                                            <Button
                                                type="button"
                                                variant="ghost"
                                                size="icon-sm"
                                                aria-label={t.removeProperty}
                                                onClick={() =>
                                                    form.setData(
                                                        'properties',
                                                        form.data.properties.filter((_, at) => at !== index),
                                                    )
                                                }
                                            >
                                                <XIcon aria-hidden="true" />
                                            </Button>
                                        )}
                                    </TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                    <Button
                        type="button"
                        variant="outline"
                        className="self-start"
                        onClick={() =>
                            form.setData('properties', [
                                ...form.data.properties,
                                { code: '', type: 'code', saved: false },
                            ])
                        }
                    >
                        <PlusIcon data-icon="inline-start" aria-hidden="true" />
                        {t.addProperty}
                    </Button>
                </CardContent>
            </Card>
            <div className="flex gap-2">
                <Button type="submit" disabled={form.processing}>
                    {next ? t.save(next) : t.saveNew}
                </Button>
                <Button
                    variant="outline"
                    render={<AppLink href={stored ? codeSystemHref(draft.url) : '/code-systems'} />}
                    nativeButton={false}
                >
                    {t.cancel}
                </Button>
            </div>
        </form>
    );
}

/** The code system editor page. */
export default function CodeSystemEdit({ url, draft, lifecycles }: Readonly<Props>) {
    const t = useConsoleMessages().editor;
    const name = draft.state === 'ready' ? draft.value.title || draft.value.name || url : url;
    const title = url === '' ? t.newTitle : t.title(name);
    const line = draft.state === 'ready' && url !== '' ? t.description(draft.value.versionId) : undefined;
    return (
        <>
            <Head title={title} />
            <PageHeader title={title} description={url === '' ? t.newLine : line} />
            {draft.state === 'failed' ? (
                <FailureNote failure={draft.failure} />
            ) : (
                <Editor draft={draft.value} lifecycles={lifecycles} />
            )}
        </>
    );
}

CodeSystemEdit.layout = ({ url, draft }: Readonly<Props>): FrameProps => ({
    crumbs:
        url === ''
            ? [{ nav: 'codeSystems', href: '/code-systems' }]
            : [
                  { nav: 'codeSystems', href: '/code-systems' },
                  {
                      title: draft.state === 'ready' ? draft.value.title || draft.value.name || url : url,
                      href: codeSystemHref(url),
                  },
              ],
});
