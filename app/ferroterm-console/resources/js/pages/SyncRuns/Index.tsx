// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    Button,
    DataTable,
    DataTableFacet,
    EmptyState,
    PageHeader,
    StatCards,
    StatusBadge,
    useFormat,
    type DataTableColumn,
    type MenuAction,
    type Stat,
} from '@ferrohealth/ui';
import { Head, router, usePage } from '@inertiajs/react';
import { RefreshCwIcon } from 'lucide-react';
import { useState } from 'react';

import { FailureNote } from '@/components/FailureNote';
import { ActivateStaged, SyncRefusals } from '@/components/SyncParts';
import { useConsoleMessages } from '@/lang';
import { useListing } from '@/lib/listing';
import { OUTCOME_TONES, runHref, type RunOutcome, type Trigger } from '@/lib/sync';
import type { FrameProps } from '@/types/global';
import type { Part, Window } from '@/types/view';

/** One run (`view::sync::RunRow`). */
type Row = {
    id: string;
    started: string;
    trigger: Trigger;
    outcome: RunOutcome;
    durationMs: number;
    taken: number;
    skipped: number;
    findings: number;
    file: string | null;
};

type Props = {
    runs: Part<Window<Row>>;
    last: Row | null;
    staged: Part<number>;
    outcome: RunOutcome[];
    trigger: Trigger[];
};

const OUTCOMES: RunOutcome[] = ['ok', 'failed', 'running', 'cancelled'];
const TRIGGERS: Trigger[] = ['schedule', 'manual', 'run-once', 'activate', 'import', 'stop-serving'];

/** The figures over the list: the last run, what waits for an activation and the last run's findings. */
function Figures({ last, staged }: Readonly<{ last: Row | null; staged: Part<number> }>) {
    const messages = useConsoleMessages();
    const t = messages.syncRuns;
    const format = useFormat();
    const stats: Stat[] = [
        {
            id: 'last',
            label: t.last,
            value: last ? format.moment(last.started) : t.noRun,
            ...(last ? { line: t.lastLine(messages.sync.outcomes[last.outcome] ?? last.outcome, last.taken) } : {}),
        },
        ...(staged.state === 'ready'
            ? [{ id: 'waiting', label: t.waiting, value: t.waitingValue(staged.value), line: t.waitingLine }]
            : []),
        ...(last
            ? [{ id: 'findings', label: t.findings, value: t.findingsValue(last.findings), line: t.findingsLine }]
            : []),
    ];
    return <StatCards stats={stats} />;
}

/** The runs, searched, filtered, sorted and paged by the console. */
function List({
    window,
    outcome,
    trigger,
}: Readonly<{ window: Window<Row>; outcome: RunOutcome[]; trigger: Trigger[] }>) {
    const messages = useConsoleMessages();
    const t = messages.syncRuns;
    const words = messages.sync;
    const format = useFormat();
    const filters = { outcome: outcome.join(',') || undefined, trigger: trigger.join(',') || undefined };
    const listing = useListing('/sync-runs', window, filters, t.search);
    const filtered = window.q !== '' || outcome.length + trigger.length > 0;
    const count = (value: number) => <span className="tabular-nums">{format.number(value)}</span>;
    const columns: DataTableColumn<Row>[] = [
        {
            id: 'started',
            accessorKey: 'started',
            header: t.started,
            cell: ({ row }) => (
                <AppLink
                    href={runHref(row.original.id)}
                    className="flex flex-col gap-0.5 underline-offset-4 hover:underline"
                >
                    <span className="font-medium">{format.moment(row.original.started)}</span>
                    {row.original.file ? (
                        <span className="text-xs text-muted-foreground">{row.original.file}</span>
                    ) : null}
                </AppLink>
            ),
        },
        {
            id: 'trigger',
            meta: { phone: 'hide' },
            header: t.trigger,
            enableSorting: false,
            cell: ({ row }) => words.triggers[row.original.trigger] ?? row.original.trigger,
        },
        {
            id: 'outcome',
            meta: { oneLine: true, phone: 'under' },
            header: t.outcome,
            enableSorting: false,
            cell: ({ row }) => (
                <StatusBadge tone={OUTCOME_TONES[row.original.outcome]}>
                    {words.outcomes[row.original.outcome] ?? row.original.outcome}
                </StatusBadge>
            ),
        },
        {
            id: 'duration',
            meta: { oneLine: true, phone: 'hide' },
            accessorKey: 'durationMs',
            header: t.duration,
            cell: ({ row }) => format.duration(Math.round(row.original.durationMs / 1000)),
        },
        {
            id: 'taken',
            meta: { phone: 'hide' },
            accessorKey: 'taken',
            header: t.taken,
            cell: ({ row }) => count(row.original.taken),
        },
        {
            id: 'skipped',
            meta: { phone: 'hide' },
            accessorKey: 'skipped',
            header: t.skipped,
            cell: ({ row }) => count(row.original.skipped),
        },
        {
            id: 'findings',
            meta: { phone: 'hide' },
            accessorKey: 'findings',
            header: t.findingsColumn,
            cell: ({ row }) => count(row.original.findings),
        },
    ];
    return (
        <DataTable<Row>
            caption={t.caption}
            columns={columns}
            rows={window.rows}
            rowId={(row) => row.id}
            page={window.page}
            sorting={window.sorting}
            onPageChange={listing.onPageChange}
            onSortingChange={listing.onSortingChange}
            search={listing.search}
            optionalColumns={['skipped']}
            hiddenColumns={[]}
            rowActions={(row) => [{ id: 'open', label: t.open, href: runHref(row.id) }]}
            filters={
                <>
                    <DataTableFacet
                        title={t.outcome}
                        options={OUTCOMES.map((value) => ({ value, label: words.outcomes[value] ?? value }))}
                        selected={outcome}
                        onChange={(picked) => listing.filter({ ...filters, outcome: picked.join(',') || undefined })}
                        clearLabel={t.clear}
                    />
                    <DataTableFacet
                        title={t.trigger}
                        options={TRIGGERS.map((value) => ({ value, label: words.triggers[value] ?? value }))}
                        selected={trigger}
                        onChange={(picked) => listing.filter({ ...filters, trigger: picked.join(',') || undefined })}
                        clearLabel={t.clear}
                    />
                </>
            }
            empty={
                <EmptyState
                    icon={<RefreshCwIcon aria-hidden="true" />}
                    title={filtered ? t.noneMatch : t.none}
                    description={filtered ? undefined : t.noneLine}
                />
            }
        />
    );
}

/** The sync runs list with its figures, the run now and the activation of what is staged. */
export default function SyncRuns({ runs, last, staged, outcome, trigger }: Readonly<Props>) {
    const t = useConsoleMessages().syncRuns;
    const { reader } = usePage().props;
    const canSync = reader?.abilities.sync === true;
    const [running, setRunning] = useState(false);
    const waiting = staged.state === 'ready' ? staged.value : 0;
    const more: MenuAction[] = [{ id: 'releases', label: t.releases, href: '/releases' }];
    return (
        <>
            <Head title={t.title} />
            <PageHeader
                title={t.title}
                description={t.description}
                primary={
                    canSync ? (
                        <Button
                            disabled={running}
                            onClick={() =>
                                router.post(
                                    '/sync-runs',
                                    {},
                                    { onStart: () => setRunning(true), onFinish: () => setRunning(false) },
                                )
                            }
                        >
                            {t.runNow}
                        </Button>
                    ) : undefined
                }
                secondary={canSync && waiting > 0 ? <ActivateStaged staged={waiting} variant="outline" /> : undefined}
                more={more}
            />
            <SyncRefusals fields={['run', 'activate']} />
            {runs.state === 'failed' ? (
                <FailureNote failure={runs.failure} />
            ) : (
                <>
                    <Figures last={last} staged={staged} />
                    <List window={runs.value} outcome={outcome} trigger={trigger} />
                </>
            )}
        </>
    );
}

SyncRuns.layout = (): FrameProps => ({ crumbs: [{ nav: 'syncRuns' }] });
