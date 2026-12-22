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
import { ColumnsIcon } from 'lucide-react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { SOURCE_TONES } from '@/lib/code-systems';
import { fill } from '@/lib/format';
import { useListing } from '@/lib/listing';
import { STATUS_TONES, historyHref, valueSetEditHref, valueSetHref } from '@/lib/value-sets';
import type { FrameProps } from '@/types/global';
import type { Part, Source, Window } from '@/types/view';

type Status = 'draft' | 'active' | 'retired' | 'unknown';

/** One value set the root publishes (`view::value_set::ValueSetRow`). */
type Row = {
    id: string;
    url: string;
    name: string;
    version: string | null;
    status: Status | null;
    publisher: string | null;
    source: Source;
    updated: string | null;
};

type Props = {
    version: string;
    valueSets: Part<Window<Row>>;
    status: Status[];
    source: Source[];
    publisher: string[];
    publishers: string[];
};

const STATUSES: Status[] = ['active', 'draft', 'retired', 'unknown'];

/** Every value set the root publishes, searched, filtered, sorted and paged by the console. */
function List({
    window,
    status,
    source,
    publisher,
    publishers,
}: Readonly<Omit<Props, 'version' | 'valueSets'> & { window: Window<Row> }>) {
    const t = useConsoleMessages().valueSets;
    const format = useFormat();
    const { reader } = usePage().props;
    const canEdit = reader?.abilities.editValueSets === true;
    const filters = {
        status: status.join(',') || undefined,
        source: source.join(',') || undefined,
        publisher: publisher.join(',') || undefined,
    };
    const listing = useListing('/value-sets', window, filters, t.search);
    const filtered = window.q !== '' || status.length + source.length + publisher.length > 0;
    const columns: DataTableColumn<Row>[] = [
        {
            id: 'name',
            accessorKey: 'name',
            header: t.name,
            cell: ({ row }) => (
                <AppLink
                    href={valueSetHref(row.original.id)}
                    className="flex flex-col gap-0.5 underline-offset-4 hover:underline"
                >
                    <span className="font-medium">{row.original.name}</span>
                    <span className="text-xs text-muted-foreground">{row.original.url}</span>
                </AppLink>
            ),
        },
        {
            id: 'version',
            meta: { phone: 'under' },
            accessorKey: 'version',
            header: t.version,
            cell: ({ row }) => row.original.version ?? '–',
        },
        {
            id: 'status',
            meta: { oneLine: true, phone: 'under' },
            accessorKey: 'status',
            header: t.status,
            cell: ({ row }) =>
                row.original.status ? (
                    <StatusBadge tone={STATUS_TONES[row.original.status] ?? 'neutral'}>
                        {t.statuses[row.original.status] ?? row.original.status}
                    </StatusBadge>
                ) : (
                    '–'
                ),
        },
        {
            id: 'publisher',
            meta: { phone: 'hide' },
            accessorKey: 'publisher',
            header: t.publisher,
            cell: ({ row }) => row.original.publisher ?? '–',
        },
        {
            id: 'source',
            meta: { oneLine: true, phone: 'hide' },
            accessorKey: 'source',
            header: t.origin,
            cell: ({ row }) => (
                <StatusBadge tone={SOURCE_TONES[row.original.source]}>
                    {t.origins[row.original.source] ?? row.original.source}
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
            optionalColumns={['publisher', 'updated']}
            hiddenColumns={['publisher']}
            rowActions={(row) => [
                { id: 'open', label: t.open, href: valueSetHref(row.id) },
                ...(row.source === 'stored'
                    ? [{ id: 'history', label: t.history, href: historyHref('ValueSet', row.id) }]
                    : []),
                ...(canEdit && row.source === 'stored'
                    ? [{ id: 'edit', label: t.edit, href: valueSetEditHref(row.id) }]
                    : []),
            ]}
            filters={
                <>
                    <DataTableFacet
                        title={t.status}
                        options={STATUSES.map((value) => ({ value, label: t.statuses[value] ?? value }))}
                        selected={status}
                        onChange={(picked) => listing.filter({ ...filters, status: picked.join(',') || undefined })}
                        clearLabel={t.clear}
                    />
                    <DataTableFacet
                        title={t.origin}
                        options={(['stored', 'loaded'] as const).map((value) => ({
                            value,
                            label: t.origins[value] ?? value,
                        }))}
                        selected={source}
                        onChange={(picked) => listing.filter({ ...filters, source: picked.join(',') || undefined })}
                        clearLabel={t.clear}
                    />
                    {publishers.length > 0 ? (
                        <DataTableFacet
                            title={t.publisher}
                            options={publishers.map((value) => ({ value, label: value }))}
                            selected={publisher}
                            onChange={(picked) =>
                                listing.filter({ ...filters, publisher: picked.join(',') || undefined })
                            }
                            clearLabel={t.clear}
                        />
                    ) : null}
                </>
            }
            empty={
                <EmptyState
                    icon={<ColumnsIcon aria-hidden="true" />}
                    title={filtered ? t.noneMatch : t.none}
                    description={filtered ? undefined : t.noneLine}
                />
            }
        />
    );
}

/** The value sets list. */
export default function ValueSets({ version, valueSets, ...rest }: Readonly<Props>) {
    const t = useConsoleMessages().valueSets;
    const { reader } = usePage().props;
    return (
        <>
            <Head title={t.title} />
            <PageHeader
                title={t.title}
                description={fill(t.description, { version })}
                primary={
                    reader?.abilities.editValueSets === true ? (
                        <Button render={<AppLink href="/value-set/new" />} nativeButton={false}>
                            {t.create}
                        </Button>
                    ) : undefined
                }
            />
            {valueSets.state === 'failed' ? (
                <FailureNote failure={valueSets.failure} />
            ) : (
                <List window={valueSets.value} {...rest} />
            )}
        </>
    );
}

ValueSets.layout = (): FrameProps => ({ crumbs: [{ nav: 'valueSets' }] });
