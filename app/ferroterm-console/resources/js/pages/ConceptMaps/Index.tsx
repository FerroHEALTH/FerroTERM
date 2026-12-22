// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    Button,
    DataTable,
    DataTableFacet,
    EmptyState,
    PageHeader,
    StatusBadge,
    useFormat,
    type DataTableColumn,
} from '@ferrohealth/ui';
import { Head, usePage } from '@inertiajs/react';
import { WorkflowIcon } from 'lucide-react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { SOURCE_TONES } from '@/lib/code-systems';
import { conceptMapEditHref, conceptMapHref } from '@/lib/concept-maps';
import { fill } from '@/lib/format';
import { useListing } from '@/lib/listing';
import { STATUS_TONES, historyHref } from '@/lib/value-sets';
import type { FrameProps } from '@/types/global';
import type { Part, Source, Window } from '@/types/view';

type Status = 'draft' | 'active' | 'retired' | 'unknown';

/** One concept map the root publishes (`view::concept_map::ConceptMapRow`). */
type Row = {
    id: string;
    url: string;
    name: string;
    version: string | null;
    status: Status | null;
    publisher: string | null;
    source: Source;
    from: string[];
    to: string[];
    mappings: number;
    updated: string | null;
};

type Props = {
    version: string;
    conceptMaps: Part<Window<Row>>;
    status: Status[];
    source: Source[];
};

const STATUSES: Status[] = ['active', 'draft', 'retired', 'unknown'];

/** Every concept map the root publishes, searched, filtered, sorted and paged by the console. */
function List({ window, status, source }: Readonly<Omit<Props, 'version' | 'conceptMaps'> & { window: Window<Row> }>) {
    const messages = useConsoleMessages();
    const t = messages.conceptMaps;
    const words = messages.valueSets;
    const format = useFormat();
    const { reader } = usePage().props;
    const canEdit = reader?.abilities.editConceptMaps === true;
    const filters = { status: status.join(',') || undefined, source: source.join(',') || undefined };
    const listing = useListing('/concept-maps', window, filters, t.search);
    const filtered = window.q !== '' || status.length + source.length > 0;
    const columns: DataTableColumn<Row>[] = [
        {
            id: 'name',
            accessorKey: 'name',
            header: t.name,
            cell: ({ row }) => (
                <AppLink
                    href={conceptMapHref(row.original.id)}
                    className="flex flex-col gap-0.5 underline-offset-4 hover:underline"
                >
                    <span className="font-medium">{row.original.name}</span>
                    <span className="text-xs text-muted-foreground">{row.original.url}</span>
                </AppLink>
            ),
        },
        {
            id: 'from',
            meta: { phone: 'hide' },
            header: t.from,
            enableSorting: false,
            cell: ({ row }) => row.original.from.join(', ') || '–',
        },
        {
            id: 'to',
            meta: { phone: 'hide' },
            header: t.to,
            enableSorting: false,
            cell: ({ row }) => row.original.to.join(', ') || '–',
        },
        {
            id: 'mappings',
            meta: { oneLine: true, phone: 'under' },
            accessorKey: 'mappings',
            header: t.mappings,
            cell: ({ row }) => <span className="tabular-nums">{format.number(row.original.mappings)}</span>,
        },
        {
            id: 'status',
            meta: { oneLine: true, phone: 'under' },
            accessorKey: 'status',
            header: t.status,
            cell: ({ row }) =>
                row.original.status ? (
                    <StatusBadge tone={STATUS_TONES[row.original.status] ?? 'neutral'}>
                        {words.statuses[row.original.status] ?? row.original.status}
                    </StatusBadge>
                ) : (
                    '–'
                ),
        },
        {
            id: 'source',
            meta: { oneLine: true, phone: 'hide' },
            accessorKey: 'source',
            header: t.origin,
            cell: ({ row }) => (
                <StatusBadge tone={SOURCE_TONES[row.original.source]}>
                    {words.origins[row.original.source] ?? row.original.source}
                </StatusBadge>
            ),
        },
        {
            id: 'updated',
            meta: { phone: 'hide' },
            accessorKey: 'updated',
            header: t.updated,
            cell: ({ row }) => (row.original.updated ? format.date(row.original.updated) : '–'),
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
            optionalColumns={['updated']}
            rowActions={(row) => [
                { id: 'open', label: t.open, href: conceptMapHref(row.id) },
                ...(row.source === 'stored'
                    ? [{ id: 'history', label: t.history, href: historyHref('ConceptMap', row.id) }]
                    : []),
                ...(canEdit && row.source === 'stored'
                    ? [{ id: 'edit', label: t.edit, href: conceptMapEditHref(row.id) }]
                    : []),
            ]}
            filters={
                <>
                    <DataTableFacet
                        title={t.status}
                        options={STATUSES.map((value) => ({ value, label: words.statuses[value] ?? value }))}
                        selected={status}
                        onChange={(picked) => listing.filter({ ...filters, status: picked.join(',') || undefined })}
                        clearLabel={t.clear}
                    />
                    <DataTableFacet
                        title={t.origin}
                        options={(['stored', 'loaded'] as const).map((value) => ({
                            value,
                            label: words.origins[value] ?? value,
                        }))}
                        selected={source}
                        onChange={(picked) => listing.filter({ ...filters, source: picked.join(',') || undefined })}
                        clearLabel={t.clear}
                    />
                </>
            }
            empty={
                <EmptyState
                    icon={<WorkflowIcon aria-hidden="true" />}
                    title={filtered ? t.noneMatch : t.none}
                    description={filtered ? undefined : t.noneLine}
                />
            }
        />
    );
}

/** The concept maps list. */
export default function ConceptMaps({ version, conceptMaps, ...rest }: Readonly<Props>) {
    const t = useConsoleMessages().conceptMaps;
    const { reader } = usePage().props;
    return (
        <>
            <Head title={t.title} />
            <PageHeader
                title={t.title}
                description={fill(t.description, { version })}
                primary={
                    reader?.abilities.editConceptMaps === true ? (
                        <Button render={<AppLink href="/concept-map/new" />} nativeButton={false}>
                            {t.create}
                        </Button>
                    ) : undefined
                }
            />
            {conceptMaps.state === 'failed' ? (
                <FailureNote failure={conceptMaps.failure} />
            ) : (
                <List window={conceptMaps.value} {...rest} />
            )}
        </>
    );
}

ConceptMaps.layout = (): FrameProps => ({ crumbs: [{ nav: 'conceptMaps' }] });
