// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    Alert,
    AlertDescription,
    AlertTitle,
    AppLink,
    Button,
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    ChartCard,
    CopyButton,
    EmptyState,
    PageHeader,
    StatCards,
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
    useFormat,
} from '@ferrohealth/ui';
import { Head } from '@inertiajs/react';
import { DatabaseIcon, TriangleAlertIcon } from 'lucide-react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { eventHref, subjectOf, type AuditRow } from '@/lib/audit';
import { codeSystemHref } from '@/lib/code-systems';
import { fill } from '@/lib/format';
import type { FhirVersion, Part } from '@/types/view';

/** One code system the server serves (`view::CodeSystemRow`). */
type CodeSystemRow = {
    url: string;
    content: string | null;
    versions: { code: string | null; isDefault: boolean }[];
};

/** One hour of calls by the kind of work (`view::overview::HourWork`). */
type HourWork = { start: string; answer: number; compute: number; other: number };

/** The calls of the last day (`view::overview::Today`). */
type Today = { requests: number; p95Ms: number | null; hourly: HourWork[] };

/** A staged item waiting for an activation (`fhir::sync::record::Waiting`). */
type Waiting = { source: string; lane: string; canonical: string; version: string };

type Props = {
    version: FhirVersion;
    codeSystems: Part<CodeSystemRow[]>;
    valueSets: Part<number | null>;
    conceptMaps: Part<number | null>;
    health: number | null;
    today: Part<Today>;
    changes: Part<AuditRow[]>;
    staged: Part<Waiting[]>;
};

/** The count a part shows: the number, or a dash when the read failed or counted nothing. */
function count(part: Part<number | null>): string {
    return part.state === 'ready' && part.value !== null ? String(part.value) : '–';
}

/** What needs attention first: a server that does not answer, and releases waiting to be activated. */
function Attention({ health, staged }: Readonly<{ health: number | null; staged: Part<Waiting[]> }>) {
    const t = useConsoleMessages().overview;
    const up = health !== null && health >= 200 && health < 300;
    const waiting = staged.state === 'ready' ? staged.value : [];
    const next = waiting[0];
    return (
        <>
            {up ? null : (
                <Alert variant="destructive">
                    <TriangleAlertIcon aria-hidden="true" />
                    <AlertTitle>{t.unreachable}</AlertTitle>
                    <AlertDescription>{t.unreachableLine(health === null ? '–' : String(health))}</AlertDescription>
                </Alert>
            )}
            {staged.state === 'failed' ? <FailureNote failure={staged.failure} /> : null}
            {next === undefined ? null : (
                <Alert>
                    <TriangleAlertIcon aria-hidden="true" />
                    <AlertTitle>{t.staged(waiting.length)}</AlertTitle>
                    <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
                        <span>{t.stagedLine(next.canonical, next.version)}</span>
                        <Button variant="outline" size="sm" render={<AppLink href="/releases" />}>
                            {t.review}
                        </Button>
                    </AlertDescription>
                </Alert>
            )}
        </>
    );
}

/** The calls of the last day by the kind of work, or why they could not be read. */
function ByWork({ today }: Readonly<{ today: Part<Today> }>) {
    const t = useConsoleMessages().overview;
    const format = useFormat();
    if (today.state === 'failed') {
        return (
            <Card>
                <CardHeader>
                    <CardTitle>{t.byWork}</CardTitle>
                </CardHeader>
                <CardContent>
                    <FailureNote failure={today.failure} />
                </CardContent>
            </Card>
        );
    }
    return (
        <ChartCard
            title={t.byWork}
            description={t.byWorkLine}
            kind="stacked-bars"
            data={today.value.hourly}
            xKey="start"
            series={[
                { key: 'answer', label: t.answer },
                { key: 'compute', label: t.compute },
                { key: 'other', label: t.other },
            ]}
            summary={t.byWorkSummary(format.number(today.value.requests))}
            formatX={(value) => format.moment(value)}
        />
    );
}

/** The latest writes to stored resources, each opening its event on the audit trail. */
function Changes({ changes }: Readonly<{ changes: Part<AuditRow[]> }>) {
    const t = useConsoleMessages().overview;
    const words = useConsoleMessages();
    const format = useFormat();
    return (
        <Card>
            <CardHeader className="flex flex-row items-center justify-between">
                <CardTitle>{t.changes}</CardTitle>
                <Button variant="ghost" size="sm" render={<AppLink href="/audit?kind=write" />}>
                    {t.viewAll}
                </Button>
            </CardHeader>
            <CardContent>
                {changes.state === 'failed' ? (
                    <FailureNote failure={changes.failure} />
                ) : changes.value.length === 0 ? (
                    <p className="text-muted-foreground text-sm">{t.noChanges}</p>
                ) : (
                    <Table>
                        <TableCaption className="sr-only">{t.changes}</TableCaption>
                        <TableHeader>
                            <TableRow>
                                <TableHead>{t.resource}</TableHead>
                                <TableHead>{t.change}</TableHead>
                                <TableHead>{t.by}</TableHead>
                                <TableHead>{t.when}</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            {changes.value.map((event) => (
                                <TableRow key={event.id}>
                                    <TableCell>
                                        <AppLink
                                            href={eventHref(event)}
                                            className="font-mono text-sm underline-offset-4 hover:underline"
                                        >
                                            {subjectOf(event, words.audit.run) ?? '–'}
                                        </AppLink>
                                    </TableCell>
                                    <TableCell>{words.audit.actions[event.action] ?? event.action}</TableCell>
                                    <TableCell>
                                        {event.actor.subject ?? event.actor.clientId ?? words.audit.noCredential}
                                    </TableCell>
                                    <TableCell className="whitespace-nowrap">{format.moment(event.recorded)}</TableCell>
                                </TableRow>
                            ))}
                        </TableBody>
                    </Table>
                )}
            </CardContent>
        </Card>
    );
}

/** What the server serves, at the reader's FHIR version. */
export default function Overview({
    version,
    codeSystems,
    valueSets,
    conceptMaps,
    health,
    today,
    changes,
    staged,
}: Readonly<Props>) {
    const t = useConsoleMessages().overview;
    const format = useFormat();
    const systems = codeSystems.state === 'ready' ? codeSystems.value : [];
    return (
        <>
            <Head title={t.title} />
            <PageHeader
                title={t.title}
                description={fill(t.description, { version })}
                primary={<Button render={<AppLink href="/operations" />}>{t.run}</Button>}
            />
            <Attention health={health} staged={staged} />
            <StatCards
                stats={[
                    { id: 'code-systems', label: t.codeSystems, value: String(systems.length) },
                    { id: 'value-sets', label: t.valueSets, value: count(valueSets) },
                    { id: 'concept-maps', label: t.conceptMaps, value: count(conceptMaps) },
                    {
                        id: 'requests',
                        label: t.requests,
                        value: today.state === 'ready' ? format.number(today.value.requests) : '–',
                        line:
                            today.state === 'ready' && today.value.p95Ms !== null
                                ? t.p95(format.number(today.value.p95Ms))
                                : undefined,
                    },
                ]}
            />
            <div className="grid gap-4 2xl:grid-cols-2">
                <ByWork today={today} />
                <Changes changes={changes} />
            </div>
            <Card>
                <CardHeader>
                    <CardTitle>{t.served}</CardTitle>
                </CardHeader>
                <CardContent>
                    {codeSystems.state === 'failed' ? (
                        <FailureNote failure={codeSystems.failure} />
                    ) : systems.length === 0 ? (
                        <EmptyState icon={<DatabaseIcon aria-hidden="true" />} title={t.none} />
                    ) : (
                        <Table>
                            <TableCaption className="sr-only">{t.served}</TableCaption>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>{t.system}</TableHead>
                                    <TableHead>{t.content}</TableHead>
                                    <TableHead>{t.versions}</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {systems.map((row) => (
                                    <TableRow key={row.url}>
                                        <TableCell>
                                            <span className="flex items-center gap-1">
                                                <AppLink
                                                    href={codeSystemHref(row.url)}
                                                    className="font-mono text-sm underline-offset-4 hover:underline"
                                                >
                                                    {row.url}
                                                </AppLink>
                                                <CopyButton
                                                    iconOnly
                                                    text={row.url}
                                                    label={fill(t.copyUrl, { url: row.url })}
                                                />
                                            </span>
                                        </TableCell>
                                        <TableCell>{row.content ?? '–'}</TableCell>
                                        <TableCell>
                                            {row.versions
                                                .map((entry) =>
                                                    entry.isDefault
                                                        ? `${entry.code ?? '–'} (${t.defaultVersion})`
                                                        : (entry.code ?? '–'),
                                                )
                                                .join(', ')}
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    )}
                </CardContent>
            </Card>
        </>
    );
}
