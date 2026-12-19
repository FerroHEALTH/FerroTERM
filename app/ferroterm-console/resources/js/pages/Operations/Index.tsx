// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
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
    FieldDescription,
    FieldLabel,
    Input,
    PageHeader,
    SegmentedChoice,
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
    StatusBadge,
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
    type Tone,
} from '@ferrohealth/ui';
import { Head, router } from '@inertiajs/react';
import { ChevronRightIcon, PlayIcon } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import type { FrameProps } from '@/types/global';
import type { Part, SystemChoice } from '@/types/view';

type Op = 'lookup' | 'validate-code' | 'subsumes' | 'expand';

/** What the runner was asked (`view::operation::Asked`). */
type Asked = {
    op: Op;
    system: string;
    version: string;
    code: string;
    codeB: string;
    url: string;
    display: string;
    filter: string;
};

/** One line of an answer (`view::operation::Line`). */
type Line = { kind: 'output' | 'property' | 'designation' | 'concept' | 'issue'; key: string; value: string };

/** What one run answered (`view::operation::Answered`). */
type Answered = { verdict: string; lines: Line[]; json: string };

type Props = { asked: Asked; systems: Part<SystemChoice[]>; request: string | null; result: Part<Answered> | null };

const OPS: Op[] = ['lookup', 'validate-code', 'subsumes', 'expand'];

/** The tone of each verdict: a found or valid answer is good news, a refusal of the code is not. */
const VERDICT_TONES: Record<string, Tone> = {
    found: 'ok',
    valid: 'ok',
    expanded: 'ok',
    equivalent: 'ok',
    subsumes: 'info',
    'subsumed-by': 'info',
    invalid: 'bad',
    'not-subsumed': 'neutral',
};

/** The value a select holds for "none", which a Select item cannot carry as an empty string. */
const NONE = '\u0000';

/** The code system and version pickers every operation but `$expand` reads. */
function SystemFields({
    draft,
    systems,
    onChange,
}: Readonly<{ draft: Asked; systems: SystemChoice[]; onChange: (change: Partial<Asked>) => void }>) {
    const t = useConsoleMessages().operations;
    const system = systems.find((choice) => choice.url === draft.system);
    const systemItems = [
        { value: NONE, label: t.noSystem },
        ...systems.map((choice) => ({ value: choice.url, label: choice.name })),
    ];
    const versionItems = [
        { value: NONE, label: t.defaultVersion },
        ...(system?.versions ?? []).map((version) => ({ value: version.code, label: version.code })),
    ];
    return (
        <>
            <Field>
                <FieldLabel htmlFor="system">{t.system}</FieldLabel>
                <Select
                    items={systemItems}
                    value={draft.system || NONE}
                    onValueChange={(value: string | null) =>
                        value !== null && onChange({ system: value === NONE ? '' : value, version: '' })
                    }
                >
                    <SelectTrigger id="system" className="w-full">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {systemItems.map((item) => (
                            <SelectItem key={item.value} value={item.value}>
                                {item.label}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
            </Field>
            <Field>
                <FieldLabel htmlFor="version">{t.version}</FieldLabel>
                <Select
                    items={versionItems}
                    value={draft.version || NONE}
                    onValueChange={(value: string | null) =>
                        value !== null && onChange({ version: value === NONE ? '' : value })
                    }
                >
                    <SelectTrigger id="version" className="w-full">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {versionItems.map((item) => (
                            <SelectItem key={item.value} value={item.value}>
                                {item.label}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
            </Field>
        </>
    );
}

/** One text field of the form. */
function Text({
    id,
    label,
    value,
    mono,
    hint,
    onChange,
}: Readonly<{
    id: string;
    label: string;
    value: string;
    mono?: boolean;
    hint?: string;
    onChange: (value: string) => void;
}>) {
    return (
        <Field>
            <FieldLabel htmlFor={id}>{label}</FieldLabel>
            <Input
                id={id}
                value={value}
                className={mono ? 'font-mono' : undefined}
                onChange={(event) => onChange(event.target.value)}
            />
            {hint ? <FieldDescription>{hint}</FieldDescription> : null}
        </Field>
    );
}

/** The label of one line of an answer. */
function useLineLabel() {
    const t = useConsoleMessages().operations;
    return (line: Line) => {
        switch (line.kind) {
            case 'output':
                return t.outputs[line.key] ?? line.key;
            case 'property':
                return t.property(line.key);
            case 'designation':
                return t.designation(line.key);
            case 'issue':
                return t.issue(line.key);
            case 'concept':
                return line.key;
        }
    };
}

/** The server's answer: the verdict, the request, every line and the JSON. */
function Result({ request, answered }: Readonly<{ request: string; answered: Answered }>) {
    const t = useConsoleMessages().operations;
    const label = useLineLabel();
    const [open, setOpen] = useState(false);
    return (
        <Card>
            <CardHeader>
                <CardTitle className="flex items-center gap-2">
                    {t.result}
                    <StatusBadge tone={VERDICT_TONES[answered.verdict] ?? 'neutral'}>
                        {t.verdicts[answered.verdict] ?? answered.verdict}
                    </StatusBadge>
                </CardTitle>
                <CardDescription className="break-all font-mono text-xs">{request}</CardDescription>
                <CardAction>
                    <CopyButton text={request} label={t.copyRequest} />
                </CardAction>
            </CardHeader>
            <CardContent className="flex flex-col gap-4">
                {answered.lines.length > 0 ? (
                    <Table>
                        <TableCaption className="sr-only">{t.caption}</TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead>{t.parameter}</TableHead>
                                <TableHead>{t.value}</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {answered.lines.map((line, index) => (
                                <TableRow key={`${line.kind}-${line.key}-${index}`}>
                                    <TableCell
                                        className={line.kind === 'concept' ? 'font-mono text-xs' : 'font-medium'}
                                    >
                                        {label(line)}
                                    </TableCell>
                                    <TableCell className="whitespace-normal break-words">{line.value || '–'}</TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                ) : null}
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
                            {answered.json}
                        </pre>
                    </CollapsibleContent>
                </Collapsible>
            </CardContent>
        </Card>
    );
}

/** The operation runner. */
export default function Operations({ asked, systems, request, result }: Readonly<Props>) {
    const t = useConsoleMessages().operations;
    const [draft, setDraft] = useState<Asked>(asked);
    const change = (patch: Partial<Asked>) => setDraft((was) => ({ ...was, ...patch }));
    const offered = systems.state === 'ready' ? systems.value : [];
    const submit = (event: FormEvent) => {
        event.preventDefault();
        const query = Object.fromEntries(Object.entries(draft).filter(([, value]) => value !== ''));
        router.get('/operations', query, { preserveState: true, preserveScroll: true });
    };
    const op = draft.op;
    return (
        <>
            <Head title={t.title} />
            <PageHeader title={t.title} description={t.description} />
            {systems.state === 'failed' ? <FailureNote failure={systems.failure} /> : null}
            <div className="grid items-start gap-4 lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
                <Card>
                    <CardHeader>
                        <SegmentedChoice
                            label={t.label}
                            name="op"
                            choices={OPS.map((value) => ({ value, label: t.ops[value] ?? value }))}
                            value={op}
                            onChange={(value) => {
                                const picked = OPS.find((candidate) => candidate === value);
                                if (picked) change({ op: picked });
                            }}
                        />
                        <CardDescription>{t.says[op]}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <form onSubmit={submit} className="flex flex-col gap-4">
                            {op === 'expand' ? (
                                <>
                                    <Text
                                        id="url"
                                        label={t.valueSet}
                                        value={draft.url}
                                        mono
                                        onChange={(url) => change({ url })}
                                    />
                                    <Text
                                        id="filter"
                                        label={t.filter}
                                        value={draft.filter}
                                        onChange={(filter) => change({ filter })}
                                    />
                                </>
                            ) : (
                                <>
                                    <SystemFields draft={draft} systems={offered} onChange={change} />
                                    <Text
                                        id="code"
                                        label={op === 'subsumes' ? t.codeA : t.code}
                                        value={draft.code}
                                        mono
                                        onChange={(code) => change({ code })}
                                    />
                                    {op === 'subsumes' ? (
                                        <Text
                                            id="codeB"
                                            label={t.codeB}
                                            value={draft.codeB}
                                            mono
                                            onChange={(codeB) => change({ codeB })}
                                        />
                                    ) : null}
                                    {op === 'validate-code' ? (
                                        <>
                                            <Text
                                                id="display"
                                                label={t.display}
                                                value={draft.display}
                                                onChange={(display) => change({ display })}
                                            />
                                            <Text
                                                id="url"
                                                label={t.valueSet}
                                                value={draft.url}
                                                mono
                                                hint={t.valueSetHint}
                                                onChange={(url) => change({ url })}
                                            />
                                        </>
                                    ) : null}
                                </>
                            )}
                            <Button type="submit" className="self-start">
                                <PlayIcon aria-hidden="true" />
                                {t.run(t.ops[op] ?? op)}
                            </Button>
                        </form>
                    </CardContent>
                </Card>
                {result === null || request === null ? (
                    <EmptyState icon={<PlayIcon aria-hidden="true" />} title={t.result} description={t.idle} />
                ) : result.state === 'failed' ? (
                    <FailureNote failure={result.failure} />
                ) : (
                    <Result request={request} answered={result.value} />
                )}
            </div>
        </>
    );
}

Operations.layout = (): FrameProps => ({ crumbs: [{ nav: 'operations' }] });
