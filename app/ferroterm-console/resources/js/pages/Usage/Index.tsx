// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    ChartCard,
    DataTable,
    EmptyState,
    PageHeader,
    StatCards,
    useFormat,
    type DataTableColumn,
    type Stat,
} from '@ferrohealth/ui';
import { Head, router } from '@inertiajs/react';
import { ActivityIcon } from 'lucide-react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { clientHref, clientName, share, type ClientRow, type Figures } from '@/lib/usage';
import type { FrameProps } from '@/types/global';
import { useListing } from '@/lib/listing';
import type { Part, Window } from '@/types/view';

/** The API usage page (`view::usage::UsageView`). */
type UsageView = {
    hours: number;
    totals: Figures;
    clients: Window<ClientRow>;
    seen: number;
    tokens: number;
    hourly: { start: string; answered: number; refused: number; failed: number }[];
};

type Props = { usage: Part<UsageView>; hours: number; windows: number[] };

/** The figures over the window: requests, clients, refusals and latency. */
function UsageFigures({ usage }: Readonly<{ usage: UsageView }>) {
    const t = useConsoleMessages().usage;
    const format = useFormat();
    const days = usage.hours / 24;
    const stats: Stat[] = [
        {
            id: 'requests',
            label: t.requests,
            value: format.number(usage.totals.requests),
            line: t.perDay(format.number(Math.round(usage.totals.requests / days))),
        },
        { id: 'clients', label: t.clients, value: format.number(usage.seen), line: t.tokenClients(usage.tokens) },
        {
            id: 'refused',
            label: t.refused,
            value: share(usage.totals.refused, usage.totals.requests),
            line: t.refusedLine(format.number(usage.totals.refused)),
        },
        {
            id: 'p95',
            label: t.p95,
            value: usage.totals.p95Ms === null ? '–' : t.p95Value(usage.totals.p95Ms),
            line: t.p95Line,
        },
    ];
    return <StatCards stats={stats} />;
}

/** The clients of the window, the busiest first, each a link to its page. */
function Clients({ usage }: Readonly<{ usage: UsageView }>) {
    const t = useConsoleMessages().usage;
    const format = useFormat();
    const window = usage.clients;
    const listing = useListing('/usage', window, { hours: usage.hours }, t.search);
    const columns: DataTableColumn<ClientRow>[] = [
        {
            id: 'client',
            header: t.client,
            enableSorting: false,
            cell: ({ row }) => (
                <AppLink
                    href={clientHref(row.original.key, usage.hours)}
                    className="font-medium underline-offset-4 hover:underline"
                >
                    {clientName(row.original.key, t)}
                </AppLink>
            ),
        },
        {
            id: 'scopes',
            meta: { phone: 'hide' },
            header: t.scopes,
            enableSorting: false,
            cell: ({ row }) => <code className="text-xs">{row.original.scopes.join(' ') || t.noScopes}</code>,
        },
        {
            id: 'requests',
            meta: { oneLine: true, phone: 'under' },
            header: t.requests,
            enableSorting: false,
            cell: ({ row }) => <span className="tabular-nums">{format.number(row.original.requests)}</span>,
        },
        {
            id: 'refused',
            meta: { phone: 'under' },
            header: t.refused,
            enableSorting: false,
            cell: ({ row }) => share(row.original.refused, row.original.requests),
        },
        {
            id: 'topOperation',
            meta: { phone: 'hide' },
            header: t.topOperation,
            enableSorting: false,
            cell: ({ row }) =>
                row.original.topOperation
                    ? (t.operations[row.original.topOperation] ?? row.original.topOperation)
                    : '–',
        },
        {
            id: 'lastCall',
            meta: { oneLine: true, phone: 'hide' },
            header: t.lastCall,
            enableSorting: false,
            cell: ({ row }) => (row.original.lastCall ? format.moment(row.original.lastCall) : '–'),
        },
    ];
    return (
        <DataTable<ClientRow>
            caption={t.caption}
            columns={columns}
            rows={window.rows}
            rowId={(row) => `${row.key.kind}:${row.key.id ?? ''}`}
            page={window.page}
            sorting={window.sorting}
            onPageChange={listing.onPageChange}
            onSortingChange={listing.onSortingChange}
            search={listing.search}
            optionalColumns={['scopes']}
            hiddenColumns={[]}
            rowActions={(row) => [{ id: 'open', label: t.open, href: clientHref(row.key, usage.hours) }]}
            empty={
                <EmptyState
                    icon={<ActivityIcon aria-hidden="true" />}
                    title={window.q === '' ? t.none : t.noneMatch}
                    description={window.q === '' ? t.noneLine : undefined}
                />
            }
        />
    );
}

/** Who calls the server, by token client, over the window the reader picked. */
export default function Usage({ usage, hours, windows }: Readonly<Props>) {
    const t = useConsoleMessages().usage;
    const format = useFormat();
    const periods = windows.map((window) => ({ value: String(window), label: t.windows[window] ?? String(window) }));
    const pick = (period: string) => router.get('/usage', { hours: period }, { preserveScroll: true });
    return (
        <>
            <Head title={t.title} />
            <PageHeader title={t.title} description={t.description} />
            {usage.state === 'failed' ? (
                <FailureNote failure={usage.failure} />
            ) : (
                <>
                    <UsageFigures usage={usage.value} />
                    <ChartCard
                        title={t.chart}
                        kind="stacked-bars"
                        data={usage.value.hourly}
                        xKey="start"
                        series={[
                            { key: 'answered', label: t.answered },
                            { key: 'refused', label: t.refused },
                            { key: 'failed', label: t.failed },
                        ]}
                        summary={t.chartSummary(
                            format.number(usage.value.totals.requests),
                            format.number(usage.value.totals.refused),
                        )}
                        periods={periods}
                        period={String(hours)}
                        onPeriodChange={pick}
                        formatX={(value) => format.moment(value)}
                    />
                    <Clients usage={usage.value} />
                </>
            )}
        </>
    );
}

Usage.layout = (): FrameProps => ({ crumbs: [{ nav: 'usage' }] });
