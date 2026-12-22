// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    DataTable,
    DataTableFacet,
    EmptyState,
    PageHeader,
    StatusBadge,
    useFormat,
    type DataTableColumn,
} from '@ferrohealth/ui';
import { Head } from '@inertiajs/react';
import { ScrollTextIcon } from 'lucide-react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { OUTCOME_TONES, eventHref, subjectOf, type AuditRow, type Kind, type Outcome, type Service } from '@/lib/audit';
import { useListing } from '@/lib/listing';
import type { FrameProps } from '@/types/global';
import type { Failure, Window } from '@/types/view';

type Props = {
    events: Window<AuditRow>;
    unread: { service: Service; failure: Failure }[];
    outcome: Outcome[];
    service: Service[];
    kind: Kind[];
};

const OUTCOMES: Outcome[] = ['success', 'refused', 'failed'];
const SERVICES: Service[] = ['ferroterm', 'ferroterm-sync'];
const KINDS: Kind[] = ['write', 'reload', 'sync_run', 'settings'];

/** Both services' events, newest first, searched, filtered and paged by the console. */
function List({ events, outcome, service, kind }: Readonly<Omit<Props, 'unread'>>) {
    const t = useConsoleMessages().audit;
    const format = useFormat();
    const filters = {
        outcome: outcome.join(',') || undefined,
        service: service.join(',') || undefined,
        kind: kind.join(',') || undefined,
    };
    const listing = useListing('/audit', events, filters, t.search);
    const filtered = events.q !== '' || outcome.length + service.length + kind.length > 0;
    const columns: DataTableColumn<AuditRow>[] = [
        {
            id: 'recorded',
            accessorKey: 'recorded',
            header: t.when,
            meta: { oneLine: true },
            cell: ({ row }) => (
                <AppLink href={eventHref(row.original)} className="tabular-nums underline-offset-4 hover:underline">
                    {format.moment(row.original.recorded)}
                </AppLink>
            ),
        },
        {
            id: 'event',
            meta: { phone: 'under' },
            header: t.event,
            enableSorting: false,
            cell: ({ row }) =>
                `${t.kinds[row.original.kind] ?? row.original.kind}, ${t.actions[row.original.action] ?? row.original.action}`,
        },
        {
            id: 'actor',
            meta: { phone: 'hide' },
            header: t.actor,
            enableSorting: false,
            cell: ({ row }) => row.original.actor.subject ?? row.original.actor.clientId ?? t.noCredential,
        },
        {
            id: 'what',
            meta: { phone: 'hide' },
            header: t.what,
            enableSorting: false,
            cell: ({ row }) => <code className="text-xs">{subjectOf(row.original, t.run) ?? '–'}</code>,
        },
        {
            id: 'outcome',
            meta: { oneLine: true, phone: 'under' },
            header: t.outcome,
            enableSorting: false,
            cell: ({ row }) => (
                <StatusBadge tone={OUTCOME_TONES[row.original.outcome]}>
                    {row.original.status === null
                        ? (t.outcomes[row.original.outcome] ?? row.original.outcome)
                        : `${t.outcomes[row.original.outcome] ?? row.original.outcome} ${row.original.status}`}
                </StatusBadge>
            ),
        },
        {
            id: 'source',
            meta: { phone: 'hide' },
            header: t.source,
            enableSorting: false,
            cell: ({ row }) => t.sources[row.original.source] ?? row.original.source,
        },
        {
            id: 'service',
            meta: { phone: 'hide' },
            header: t.service,
            enableSorting: false,
            cell: ({ row }) => t.services[row.original.service] ?? row.original.service,
        },
    ];
    const facet = <T extends string>(
        title: string,
        values: T[],
        picked: T[],
        words: Record<string, string>,
        key: string,
    ) => (
        <DataTableFacet
            title={title}
            options={values.map((value) => ({ value, label: words[value] ?? value }))}
            selected={picked}
            onChange={(chosen) => listing.filter({ ...filters, [key]: chosen.join(',') || undefined })}
            clearLabel={t.clear}
        />
    );
    return (
        <DataTable<AuditRow>
            caption={t.caption}
            columns={columns}
            rows={events.rows}
            rowId={(row) => `${row.service}:${row.id}`}
            page={events.page}
            sorting={events.sorting}
            onPageChange={listing.onPageChange}
            onSortingChange={listing.onSortingChange}
            search={listing.search}
            optionalColumns={['service']}
            rowActions={(row) => [{ id: 'open', label: t.open, href: eventHref(row) }]}
            filters={
                <>
                    {facet(t.outcome, OUTCOMES, outcome, t.outcomes, 'outcome')}
                    {facet(t.event, KINDS, kind, t.kinds, 'kind')}
                    {facet(t.service, SERVICES, service, t.services, 'service')}
                </>
            }
            empty={
                <EmptyState
                    icon={<ScrollTextIcon aria-hidden="true" />}
                    title={filtered ? t.noneMatch : t.none}
                    description={filtered ? undefined : t.noneLine}
                />
            }
        />
    );
}

/** The audit trails of the server and the sync service; a trail that cannot be read says so above the rest. */
export default function Audit({ events, unread, outcome, service, kind }: Readonly<Props>) {
    const t = useConsoleMessages().audit;
    return (
        <>
            <Head title={t.title} />
            <PageHeader title={t.title} description={t.description} />
            {unread.map(({ service: which, failure }) => (
                <section key={which} aria-label={t.unread(t.services[which] ?? which)} className="flex flex-col gap-2">
                    <p className="text-sm font-medium">{t.unread(t.services[which] ?? which)}</p>
                    <FailureNote failure={failure} />
                </section>
            ))}
            <List events={events} outcome={outcome} service={service} kind={kind} />
        </>
    );
}

Audit.layout = (): FrameProps => ({ crumbs: [{ nav: 'audit' }] });
