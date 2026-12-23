// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    buttonVariants,
    DefinitionList,
    OverviewPage,
    StatusBadge,
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
    useFormat,
    type AttentionItem,
    type OverviewStats,
} from '@ferrohealth/ui';
import { Head } from '@inertiajs/react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { eventHref, subjectOf, type AuditRow } from '@/lib/audit';
import { fill } from '@/lib/format';
import type { FrameProps } from '@/types/global';
import type { Failure, FhirVersion, Part } from '@/types/view';

/** One code system the server serves (`view::CodeSystemRow`). */
type CodeSystemRow = {
    url: string;
    content: string | null;
    versions: { code: string | null; isDefault: boolean }[];
};

/** The calls of one operation group by how they were answered (`view::overview::OperationCalls`). */
type OperationCalls = { operation: string; answered: number; refused: number; failed: number };

/** The calls of the last day (`view::overview::Today`). */
type Today = { requests: number; refused: number; failed: number; p95Ms: number | null; operations: OperationCalls[] };

/** A staged item waiting for an activation (`fhir::sync::record::Waiting`). */
type Waiting = { source: string; lane: string; canonical: string; version: string };

/** The sync service's releases (`view::overview::ReleaseState`). */
type Releases = { served: number; staged: Waiting[] };

/** A run of one caller's writes to one resource: its newest write and the run's length (`view::overview::Change`). */
type Change = AuditRow & { count: number };

type Props = {
    version: FhirVersion;
    codeSystems: Part<CodeSystemRow[]>;
    valueSets: Part<number | null>;
    conceptMaps: Part<number | null>;
    health: number | null;
    today: Part<Today>;
    changes: Part<Change[]>;
    releases: Part<Releases>;
};

/** The parts of the page whose read can fail, each with the page that holds all of it. */
const READS = [
    ['codeSystems', '/code-systems'],
    ['valueSets', '/value-sets'],
    ['conceptMaps', '/concept-maps'],
    ['usage', '/usage'],
    ['changes', '/audit'],
    ['releases', '/releases'],
] as const;

/** The value of a part, or `null` when its read failed. */
function valueOf<T>(part: Part<T>): T | null {
    return part.state === 'ready' ? part.value : null;
}

/** Whether the health route answered a success. */
function isUp(health: number | null): boolean {
    return health !== null && health >= 200 && health < 300;
}

/** The calls of `operation` today, or `null` when the usage could not be read. */
function callsTo(today: Today | null, operation: string): number | null {
    if (today === null) return null;
    const found = today.operations.find((row) => row.operation === operation);
    return found ? found.answered + found.refused + found.failed : 0;
}

/** The latest changes to stored resources, each opening its newest event on the audit trail. */
function Changes({ changes }: Readonly<{ changes: Part<Change[]> }>) {
    const words = useConsoleMessages();
    const t = words.overview;
    const format = useFormat();
    const byWhom = (change: Change) => {
        const who = change.actor.clientId ?? change.actor.subject;
        return who === null ? words.audit.noCredential : t.byLine(who);
    };
    if (changes.state === 'failed') return <FailureNote failure={changes.failure} />;
    if (changes.value.length === 0) return <p className="text-sm text-muted-foreground">{t.noChanges}</p>;
    return (
        <Table>
            <TableCaption className="sr-only">{t.changes}</TableCaption>
            <TableHeader>
                <TableRow>
                    <TableHead>{t.resource}</TableHead>
                    <TableHead>{t.change}</TableHead>
                    <TableHead className="text-right">{t.when}</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                {changes.value.map((change) => (
                    <TableRow key={change.id}>
                        <TableCell>
                            <AppLink
                                href={eventHref(change)}
                                className="font-mono text-sm underline-offset-4 hover:underline"
                            >
                                {subjectOf(change, words.audit.run) ?? '–'}
                            </AppLink>
                            <div className="text-xs text-muted-foreground">{byWhom(change)}</div>
                        </TableCell>
                        <TableCell>
                            {words.audit.actions[change.action] ?? change.action}
                            {change.count > 1 ? (
                                <div className="text-xs text-muted-foreground">
                                    {t.writes(change.count, format.number(change.count))}
                                </div>
                            ) : null}
                        </TableCell>
                        <TableCell oneLine className="text-right">
                            {format.moment(change.recorded)}
                        </TableCell>
                    </TableRow>
                ))}
            </TableBody>
        </Table>
    );
}

/** The server, the sync service and the FHIR version the reader reads at. */
function Services({
    health,
    releases,
    version,
}: Readonly<{ health: number | null; releases: Part<Releases>; version: FhirVersion }>) {
    const t = useConsoleMessages().overview;
    const format = useFormat();
    const up = isUp(health);
    const sync = valueOf(releases);
    return (
        <DefinitionList
            items={[
                {
                    id: 'server',
                    label: t.server,
                    value: health === null ? t.healthSilent : t.healthAnswered(String(health)),
                    aside: <StatusBadge tone={up ? 'ok' : 'bad'}>{up ? t.serving : t.down}</StatusBadge>,
                },
                {
                    id: 'sync',
                    label: t.sync,
                    value:
                        sync === null
                            ? t.notRead
                            : t.syncLine(sync.served, format.number(sync.served), format.number(sync.staged.length)),
                    aside: (
                        <StatusBadge tone={sync === null ? 'bad' : 'ok'}>
                            {sync === null ? t.unreached : t.serving}
                        </StatusBadge>
                    ),
                },
                { id: 'version', label: t.version, value: fill(t.versionLine, { version }) },
            ]}
        />
    );
}

/** What the server serves at the reader's FHIR version: four figures, what needs attention, the day's calls, the services and the latest changes. */
export default function Overview({
    version,
    codeSystems,
    valueSets,
    conceptMaps,
    health,
    today,
    changes,
    releases,
}: Readonly<Props>) {
    const words = useConsoleMessages();
    const t = words.overview;
    const format = useFormat();
    const n = format.number;
    const systems = valueOf(codeSystems);
    const day = valueOf(today);
    const waiting = valueOf(releases)?.staged ?? [];
    const named = (operation: string) => words.usage.operations[operation] ?? operation;
    const callsLine = (operation: string, line: (count: number, shown: string) => string) => {
        const calls = callsTo(day, operation);
        return calls === null ? t.notRead : line(calls, n(calls));
    };
    const parts: Record<(typeof READS)[number][0], Part<unknown>> = {
        codeSystems,
        valueSets,
        conceptMaps,
        usage: today,
        changes,
        releases,
    };

    const attention: AttentionItem[] = [];
    if (!isUp(health)) {
        attention.push({
            id: 'health',
            title: t.unreachable,
            meta: health === null ? t.healthSilent : t.healthAnswered(String(health)),
            tone: 'bad',
            state: t.down,
            href: '/server',
        });
    }
    const next = waiting[0];
    if (next !== undefined) {
        attention.push({
            id: 'staged',
            title: t.staged(waiting.length, n(waiting.length)),
            meta: t.stagedLine(next.canonical, next.version),
            tone: 'warn',
            state: t.stagedState,
            href: '/releases',
        });
    }
    if (day !== null && day.failed > 0) {
        attention.push({
            id: 'failing',
            title: t.failing(day.failed, n(day.failed)),
            meta: t.failingLine,
            tone: 'bad',
            state: t.failingState,
            href: '/usage',
        });
    }
    for (const [id, href] of READS) {
        const part = parts[id];
        if (part.state === 'failed') attention.push(readFailed(id, t.parts[id], part.failure, href));
    }

    function readFailed(id: string, part: string, failure: Failure, href: string): AttentionItem {
        return {
            id: `failed-${id}`,
            title: fill(t.readFailed, { part }),
            meta: words.failure[failure.kind],
            tone: 'bad',
            state: t.notReadState,
            href,
        };
    }

    const versions = systems?.reduce((sum, row) => sum + row.versions.length, 0) ?? 0;
    const stats: OverviewStats = [
        {
            id: 'code-systems',
            label: t.codeSystems,
            value: systems === null ? '–' : n(systems.length),
            line: systems === null ? t.notRead : t.versionsLine(versions, n(versions)),
        },
        {
            id: 'value-sets',
            label: t.valueSets,
            value: valueOf(valueSets) === null ? '–' : n(valueOf(valueSets) ?? 0),
            line: callsLine('expand', t.expansions),
        },
        {
            id: 'concept-maps',
            label: t.conceptMaps,
            value: valueOf(conceptMaps) === null ? '–' : n(valueOf(conceptMaps) ?? 0),
            line: callsLine('translate', t.translations),
        },
        {
            id: 'requests',
            label: t.requests,
            value: day === null ? '–' : n(day.requests),
            line:
                day === null
                    ? t.notRead
                    : t.requestsLine(day.p95Ms === null ? '–' : n(day.p95Ms), day.refused, n(day.refused)),
        },
    ];

    const operations = day?.operations ?? [];
    const busiest = operations[0];
    let summary = fill(t.readFailed, { part: t.parts.usage });
    if (day !== null) {
        summary =
            busiest === undefined ? t.noRequests : t.byOperationSummary(n(day.requests), named(busiest.operation));
    }

    return (
        <>
            <Head title={t.title} />
            <OverviewPage
                description={fill(t.description, { version })}
                primary={
                    <AppLink href="/operations" className={buttonVariants()}>
                        {t.run}
                    </AppLink>
                }
                stats={stats}
                attention={{ items: attention }}
                charts={[
                    {
                        title: t.byOperation,
                        description: t.byOperationLine,
                        kind: 'stacked-bars',
                        data: operations.map((row) => ({ ...row, operation: named(row.operation) })),
                        xKey: 'operation',
                        series: [
                            { key: 'answered', label: words.usage.answered },
                            { key: 'refused', label: words.usage.refused },
                            { key: 'failed', label: words.usage.failed },
                        ],
                        summary,
                    },
                ]}
                details={{
                    status: {
                        title: t.services,
                        link: { label: t.serverPage, href: '/server' },
                        children: <Services health={health} releases={releases} version={version} />,
                    },
                    table: {
                        title: t.changes,
                        link: { label: t.viewAll, href: '/audit?kind=write' },
                        children: <Changes changes={changes} />,
                    },
                }}
            />
        </>
    );
}

Overview.layout = (): FrameProps => ({ crumbs: [{ nav: 'overview' }] });
