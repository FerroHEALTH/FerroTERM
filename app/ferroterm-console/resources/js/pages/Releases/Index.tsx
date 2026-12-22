// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    Button,
    Card,
    CardAction,
    CardContent,
    CardDescription,
    CardHeader,
    CardTitle,
    DataTable,
    DataTableFacet,
    EmptyState,
    PageHeader,
    StatusBadge,
    useFormat,
    type DataTableColumn,
} from '@ferrohealth/ui';
import { Head, usePage, usePoll } from '@inertiajs/react';
import { PackageIcon } from 'lucide-react';
import { useState } from 'react';

import { FailureNote } from '@/components/FailureNote';
import { ImportSheet } from '@/components/ImportSheet';
import { CancelBuild, ImportSteps, SyncRefusals } from '@/components/SyncParts';
import { useConsoleMessages } from '@/lang';
import { useListing } from '@/lib/listing';
import { reached, releaseDay, releaseHref, runHref, type ImportView } from '@/lib/sync';
import type { FrameProps } from '@/types/global';
import type { Part, Window } from '@/types/view';

type State = 'served' | 'staged';

/** One release (`view::sync::ReleaseRow`). */
type Row = {
    key: string;
    name: string | null;
    system: string;
    systemName: string | null;
    version: string | null;
    released: string | null;
    bytes: number | null;
    state: State;
    source: string | null;
};

/** The import the service is building (`view::sync::Building`). */
type Building = { id: string; started: string; import: ImportView };

type Props = {
    releases: Part<Window<Row>>;
    building: Part<Building | null>;
    state: State[];
};

/** How often a page with a running import asks for it again. */
const FOLLOW_MS = 2000;

const STATE_TONES = { served: 'ok', staged: 'warn' } as const;

/** The import being built: its file, its size, its steps and its cancel. */
function BuildingCard({ building, canSync }: Readonly<{ building: Building; canSync: boolean }>) {
    const messages = useConsoleMessages();
    const t = messages.releases;
    const format = useFormat();
    const { index, count, step } = reached(building.import.steps);
    const progress = building.import.build;
    // The build step names the build's own stage and share, once the build has said.
    const now =
        step?.step === 'build' && progress
            ? messages.sync.buildAt(messages.sync.buildStages[progress.stage] ?? '', progress.percent)
            : (messages.sync.steps[step?.step ?? 'other'] ?? '');
    return (
        <Card>
            <CardHeader>
                <CardTitle className="flex flex-wrap items-center gap-2">
                    {building.import.file}
                    <StatusBadge tone="info">{t.building}</StatusBadge>
                </CardTitle>
                <CardDescription>
                    {t.buildingLine(format.bytes(building.import.bytes), format.moment(building.started))}
                </CardDescription>
                <CardAction className="flex gap-2">
                    <Button variant="outline" render={<AppLink href={runHref(building.id)} />} nativeButton={false}>
                        {t.openRun}
                    </Button>
                    {canSync ? <CancelBuild id={building.id} /> : null}
                </CardAction>
            </CardHeader>
            <CardContent className="flex flex-col gap-3">
                <p className="text-sm font-medium">{messages.sync.stepOf(index, count, now)}</p>
                <ImportSteps steps={building.import.steps} />
            </CardContent>
        </Card>
    );
}

/** The staged and the served releases, searched, filtered, sorted and paged by the console. */
function List({ window, state }: Readonly<{ window: Window<Row>; state: State[] }>) {
    const t = useConsoleMessages().releases;
    const format = useFormat();
    const filters = { state: state.join(',') || undefined };
    const listing = useListing('/releases', window, filters, t.search);
    const filtered = window.q !== '' || state.length > 0;
    const columns: DataTableColumn<Row>[] = [
        {
            id: 'release',
            header: t.release,
            enableSorting: false,
            cell: ({ row }) => {
                const title = row.original.version ?? row.original.name ?? row.original.system;
                return row.original.name ? (
                    <AppLink
                        href={releaseHref(row.original.name)}
                        className="flex flex-col gap-0.5 underline-offset-4 hover:underline"
                    >
                        <span className="font-medium">{title}</span>
                        <span className="text-xs text-muted-foreground">{row.original.name}</span>
                    </AppLink>
                ) : (
                    <span className="flex flex-col gap-0.5">
                        <span className="font-medium">{title}</span>
                        <span className="text-xs text-muted-foreground">{t.from(row.original.source ?? '')}</span>
                    </span>
                );
            },
        },
        {
            id: 'system',
            meta: { phone: 'hide' },
            accessorKey: 'system',
            header: t.system,
            cell: ({ row }) => (
                <span className="flex flex-col gap-0.5">
                    <span>{row.original.systemName ?? row.original.system}</span>
                    {row.original.systemName ? (
                        <span className="text-xs text-muted-foreground">{row.original.system}</span>
                    ) : null}
                </span>
            ),
        },
        {
            id: 'released',
            meta: { phone: 'hide' },
            accessorKey: 'released',
            header: t.released,
            cell: ({ row }) => (row.original.released ? format.date(releaseDay(row.original.released)) : '–'),
        },
        {
            id: 'bytes',
            meta: { oneLine: true, phone: 'hide' },
            accessorKey: 'bytes',
            header: t.size,
            cell: ({ row }) =>
                row.original.bytes === null ? (
                    '–'
                ) : (
                    <span className="tabular-nums">{format.bytes(row.original.bytes)}</span>
                ),
        },
        {
            id: 'state',
            meta: { oneLine: true, phone: 'under' },
            accessorKey: 'state',
            header: t.state,
            cell: ({ row }) => (
                <StatusBadge tone={STATE_TONES[row.original.state]}>
                    {t.states[row.original.state] ?? row.original.state}
                </StatusBadge>
            ),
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
            rowActions={(row) => (row.name ? [{ id: 'open', label: t.open, href: releaseHref(row.name) }] : [])}
            filters={
                <DataTableFacet
                    title={t.state}
                    options={(['served', 'staged'] as const).map((value) => ({
                        value,
                        label: t.states[value] ?? value,
                    }))}
                    selected={state}
                    onChange={(picked) => listing.filter({ state: picked.join(',') || undefined })}
                    clearLabel={t.clear}
                />
            }
            empty={
                <EmptyState
                    icon={<PackageIcon aria-hidden="true" />}
                    title={filtered ? t.noneMatch : t.none}
                    description={filtered ? undefined : t.noneLine}
                />
            }
        />
    );
}

/** The releases list, led by the import being built. */
export default function Releases({ releases, building, state }: Readonly<Props>) {
    const t = useConsoleMessages().releases;
    const page = usePage();
    const canSync = page.props.reader?.abilities.sync === true;
    // The code systems list opens the import with `?import=1`.
    const [importing, setImporting] = useState(
        () => new URL(page.url, 'http://console').searchParams.get('import') === '1',
    );
    const running = building.state === 'ready' && building.value !== null;
    usePoll(FOLLOW_MS, { only: ['releases', 'building'] }, { autoStart: running });
    return (
        <>
            <Head title={t.title} />
            <PageHeader
                title={t.title}
                description={t.description}
                primary={canSync ? <Button onClick={() => setImporting(true)}>{t.import}</Button> : undefined}
                secondary={
                    <Button variant="outline" render={<AppLink href="/sync-runs" />} nativeButton={false}>
                        {t.syncRuns}
                    </Button>
                }
            />
            <SyncRefusals fields={['cancel']} />
            {building.state === 'failed' && releases.state !== 'failed' ? (
                <FailureNote failure={building.failure} />
            ) : null}
            {building.state === 'ready' && building.value ? (
                <BuildingCard building={building.value} canSync={canSync} />
            ) : null}
            {releases.state === 'failed' ? (
                <FailureNote failure={releases.failure} />
            ) : (
                <List window={releases.value} state={state} />
            )}
            {canSync ? <ImportSheet open={importing} onOpenChange={setImporting} /> : null}
        </>
    );
}

Releases.layout = (): FrameProps => ({ crumbs: [{ nav: 'releases' }] });
