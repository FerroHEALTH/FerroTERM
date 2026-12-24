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
import { DatabaseIcon } from 'lucide-react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { SOURCE_TONES, codeSystemEditHref, codeSystemHref, hierarchyHref } from '@/lib/code-systems';
import { fill } from '@/lib/format';
import { useListing } from '@/lib/listing';
import type { FrameProps } from '@/types/global';
import type { Part, Source, Window } from '@/types/view';

/** One code system the root declares (`view::code_system::CodeSystemRow`). */
type Row = {
    url: string;
    name: string;
    versions: number;
    defaultVersion: string | null;
    content: string | null;
    source: Source;
    updated: string | null;
};

type Props = { version: string; codeSystems: Part<Window<Row>>; unnamed: boolean; source: Source[] };

/**
 * Whether the root of FHIR `version` says how much of each code system it holds: the
 * TerminologyCapabilities of R4 and R4B has no `codeSystem.content`, which R5 adds.
 */
function declaresContent(version: string): boolean {
    return version !== 'R4' && version !== 'R4B';
}

/** Every code system the root declares, searched, filtered, sorted and paged by the console. */
function List({ version, window, source }: Readonly<{ version: string; window: Window<Row>; source: Source[] }>) {
    const t = useConsoleMessages().codeSystems;
    const format = useFormat();
    const { reader } = usePage().props;
    const canEdit = reader?.abilities.editCodeSystems === true;
    const listing = useListing('/code-systems', window, { source: source.join(',') || undefined }, t.search);
    const columns: DataTableColumn<Row>[] = [
        {
            id: 'name',
            accessorKey: 'name',
            header: t.name,
            cell: ({ row }) => (
                <AppLink
                    href={codeSystemHref(row.original.url)}
                    className="font-medium underline-offset-4 hover:underline"
                >
                    {row.original.name}
                </AppLink>
            ),
        },
        {
            id: 'url',
            meta: { phone: 'hide' },
            accessorKey: 'url',
            header: t.canonical,
            cell: ({ row }) => <code className="text-xs text-muted-foreground">{row.original.url}</code>,
        },
        {
            id: 'versions',
            meta: { oneLine: true, phone: 'under' },
            accessorKey: 'versions',
            header: t.versions,
            cell: ({ row }) => (
                <span className="tabular-nums">
                    {row.original.versions}
                    {row.original.defaultVersion ? (
                        <span className="text-muted-foreground"> · {row.original.defaultVersion}</span>
                    ) : null}
                </span>
            ),
        },
        ...(declaresContent(version)
            ? [
                  {
                      id: 'content',
                      meta: { phone: 'hide' },
                      accessorKey: 'content',
                      header: t.content,
                      cell: ({ row }: { row: { original: Row } }) =>
                          row.original.content
                              ? (t.contents[row.original.content] ?? row.original.content)
                              : t.undeclared,
                  } satisfies DataTableColumn<Row>,
              ]
            : []),
        {
            id: 'source',
            meta: { oneLine: true, phone: 'under' },
            accessorKey: 'source',
            header: t.source,
            cell: ({ row }) => (
                <StatusBadge tone={SOURCE_TONES[row.original.source]}>{t.sources[row.original.source]}</StatusBadge>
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
            rowId={(row) => row.url}
            page={window.page}
            sorting={window.sorting}
            onPageChange={listing.onPageChange}
            onSortingChange={listing.onSortingChange}
            search={listing.search}
            optionalColumns={['url', 'content', 'updated']}
            hiddenColumns={[]}
            rowActions={(row) => [
                {
                    id: 'browse',
                    label: t.browse,
                    href: hierarchyHref(row.url),
                },
                ...(canEdit && row.source === 'stored'
                    ? [{ id: 'edit', label: t.edit, href: codeSystemEditHref(row.url) }]
                    : []),
            ]}
            filters={
                <DataTableFacet
                    title={t.source}
                    options={(['index', 'stored', 'loaded'] as const).map((value) => ({
                        value,
                        label: t.sources[value],
                    }))}
                    selected={source}
                    onChange={(picked) => listing.filter({ source: picked.join(',') || undefined })}
                    clearLabel={t.clear}
                />
            }
            empty={
                <EmptyState
                    icon={<DatabaseIcon aria-hidden="true" />}
                    title={window.q || source.length > 0 ? t.noneMatch : t.none}
                    description={window.q || source.length > 0 ? undefined : t.noneLine}
                />
            }
        />
    );
}

/** The code systems list. */
export default function CodeSystems({ version, codeSystems, unnamed, source }: Readonly<Props>) {
    const t = useConsoleMessages().codeSystems;
    const { reader } = usePage().props;
    const canSync = reader?.abilities.sync === true;
    return (
        <>
            <Head title={t.title} />
            <PageHeader
                title={t.title}
                description={fill(t.description, { version })}
                primary={
                    canSync ? (
                        <Button render={<AppLink href="/releases?import=1" />} nativeButton={false}>
                            {t.importRelease}
                        </Button>
                    ) : undefined
                }
                secondary={
                    reader?.abilities.editCodeSystems === true ? (
                        <Button variant="outline" render={<AppLink href="/code-system/new" />} nativeButton={false}>
                            {t.create}
                        </Button>
                    ) : undefined
                }
            />
            {unnamed ? <p className="text-sm text-muted-foreground">{t.unnamed}</p> : null}
            {codeSystems.state === 'failed' ? (
                <FailureNote failure={codeSystems.failure} />
            ) : (
                <List version={version} window={codeSystems.value} source={source} />
            )}
        </>
    );
}

CodeSystems.layout = (): FrameProps => ({ crumbs: [{ nav: 'codeSystems' }] });
