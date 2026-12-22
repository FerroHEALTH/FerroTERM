// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    DataTable,
    DataTableFacet,
    EmptyState,
    PageHeader,
    useFormat,
    type DataTableColumn,
} from '@ferrohealth/ui';
import { Head } from '@inertiajs/react';
import { HistoryIcon } from 'lucide-react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { useListing } from '@/lib/listing';
import { historyHref, type ResourceType } from '@/lib/value-sets';
import type { FrameProps } from '@/types/global';
import type { Part, Window } from '@/types/view';

type Interaction = 'create' | 'update' | 'delete';

/** One revision (`view::history::RevisionRow`). */
type Row = {
    key: string;
    resourceType: ResourceType;
    id: string;
    name: string;
    revision: string | null;
    interaction: Interaction | null;
    when: string | null;
};

type Props = { revisions: Part<Window<Row>>; resourceType: ResourceType[]; interaction: Interaction[] };

const TYPES: ResourceType[] = ['CodeSystem', 'ValueSet', 'ConceptMap'];
const INTERACTIONS: Interaction[] = ['create', 'update', 'delete'];

/** Every revision of every stored resource, newest first. */
function List({ window, resourceType, interaction }: Readonly<Omit<Props, 'revisions'> & { window: Window<Row> }>) {
    const t = useConsoleMessages().history;
    const format = useFormat();
    const filters = {
        type: resourceType.join(',') || undefined,
        interaction: interaction.join(',') || undefined,
    };
    const listing = useListing('/history', window, filters, t.search);
    const filtered = window.q !== '' || resourceType.length + interaction.length > 0;
    const columns: DataTableColumn<Row>[] = [
        {
            id: 'name',
            accessorKey: 'name',
            header: t.resource,
            cell: ({ row }) => (
                <AppLink
                    href={historyHref(row.original.resourceType, row.original.id, row.original.revision ?? undefined)}
                    className="font-medium underline-offset-4 hover:underline"
                >
                    {row.original.name}
                </AppLink>
            ),
        },
        {
            id: 'type',
            meta: { phone: 'hide' },
            accessorKey: 'resourceType',
            header: t.type,
            cell: ({ row }) => t.types[row.original.resourceType] ?? row.original.resourceType,
        },
        {
            id: 'revision',
            meta: { phone: 'hide' },
            accessorKey: 'revision',
            header: t.revision,
            enableSorting: false,
            cell: ({ row }) => (row.original.revision ? `v${row.original.revision}` : '–'),
        },
        {
            id: 'interaction',
            meta: { phone: 'under' },
            accessorKey: 'interaction',
            header: t.interaction,
            cell: ({ row }) => (row.original.interaction ? t.interactions[row.original.interaction] : '–'),
        },
        {
            id: 'when',
            meta: { oneLine: true, phone: 'under' },
            accessorKey: 'when',
            header: t.when,
            cell: ({ row }) => (row.original.when ? format.moment(row.original.when) : '–'),
        },
    ];
    return (
        <DataTable<Row>
            caption={t.caption}
            columns={columns}
            rows={window.rows}
            rowId={(row) => row.key}
            page={window.page}
            sorting={window.sorting}
            onPageChange={listing.onPageChange}
            onSortingChange={listing.onSortingChange}
            search={listing.search}
            filters={
                <>
                    <DataTableFacet
                        title={t.type}
                        options={TYPES.map((value) => ({ value, label: t.types[value] ?? value }))}
                        selected={resourceType}
                        onChange={(picked) => listing.filter({ ...filters, type: picked.join(',') || undefined })}
                        clearLabel={t.clear}
                    />
                    <DataTableFacet
                        title={t.interaction}
                        options={INTERACTIONS.map((value) => ({ value, label: t.interactions[value] ?? value }))}
                        selected={interaction}
                        onChange={(picked) =>
                            listing.filter({ ...filters, interaction: picked.join(',') || undefined })
                        }
                        clearLabel={t.clear}
                    />
                </>
            }
            empty={
                <EmptyState
                    icon={<HistoryIcon aria-hidden="true" />}
                    title={filtered ? t.noneMatch : t.none}
                    description={filtered ? undefined : t.noneLine}
                />
            }
        />
    );
}

/** The history list. */
export default function History({ revisions, ...rest }: Readonly<Props>) {
    const t = useConsoleMessages().history;
    return (
        <>
            <Head title={t.title} />
            <PageHeader title={t.title} description={t.description} />
            {revisions.state === 'failed' ? (
                <FailureNote failure={revisions.failure} />
            ) : (
                <List window={revisions.value} {...rest} />
            )}
        </>
    );
}

History.layout = (): FrameProps => ({ crumbs: [{ nav: 'history' }] });
