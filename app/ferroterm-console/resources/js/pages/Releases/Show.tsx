// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    Button,
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    ConfirmDialog,
    CopyButton,
    DefinitionList,
    PageHeader,
    StatusBadge,
    useFormat,
    useLocale,
    type MenuAction,
} from '@ferrohealth/ui';
import { Head, router, usePage } from '@inertiajs/react';
import { DownloadIcon } from 'lucide-react';
import { useState } from 'react';

import { FailureNote } from '@/components/FailureNote';
import { ImportSteps, SyncRefusals } from '@/components/SyncParts';
import { useConsoleMessages } from '@/lang';
import { byteSize } from '@/lib/format';
import { logHref, releaseDay, runHref, type ImportView } from '@/lib/sync';
import type { FrameProps } from '@/types/global';
import type { Part } from '@/types/view';

/** The run that imported a release (`view::sync::ImportedBy`). */
type ImportedBy = { run: string; started: string; import: ImportView };

/** A served release (`view::sync::ReleasePage`). */
type Release = {
    name: string;
    system: string;
    systemName: string | null;
    version: string | null;
    released: string | null;
    bytes: number;
    others: number;
    imported: ImportedBy | null;
};

type Props = { name: string; release: Part<Release> };

/** The title of a release: its code system's name and its version. */
function titleOf(release: Release): string {
    return [release.systemName ?? release.system, release.version].filter(Boolean).join(' ');
}

/** The stop of a release, after a confirmation that names what it does. */
function StopDialog({
    release,
    open,
    onOpenChange,
}: Readonly<{ release: Release; open: boolean; onOpenChange: (open: boolean) => void }>) {
    const t = useConsoleMessages().release;
    const [processing, setProcessing] = useState(false);
    return (
        <ConfirmDialog
            open={open}
            onOpenChange={onOpenChange}
            title={t.stopTitle(titleOf(release))}
            description={t.stopLine}
            confirmLabel={t.stopConfirm}
            destructive
            processing={processing}
            onConfirm={() =>
                router.post(
                    '/release/stop',
                    { name: release.name },
                    {
                        preserveScroll: true,
                        onStart: () => setProcessing(true),
                        onFinish: () => {
                            setProcessing(false);
                            onOpenChange(false);
                        },
                    },
                )
            }
        />
    );
}

/** One served release: its facts, the import that built it and its stop. */
function ReleaseView({ release }: Readonly<{ release: Release }>) {
    const messages = useConsoleMessages();
    const t = messages.release;
    const format = useFormat();
    const locale = useLocale();
    const { reader } = usePage().props;
    const canSync = reader?.abilities.sync === true;
    const [stopping, setStopping] = useState(false);
    const size = byteSize(locale, release.bytes);
    const released = release.released ? format.date(releaseDay(release.released)) : null;
    const imported = release.imported;
    const more: MenuAction[] = canSync
        ? [{ id: 'stop', label: t.stop, destructive: true, onSelect: () => setStopping(true) }]
        : [];
    return (
        <>
            <PageHeader
                title={titleOf(release)}
                description={
                    <span className="flex flex-wrap items-center gap-x-3 gap-y-1">
                        <StatusBadge tone="ok">{t.served}</StatusBadge>
                        <span>{t.meta(released, size)}</span>
                    </span>
                }
                secondary={
                    imported ? (
                        <Button
                            variant="outline"
                            render={<a href={logHref(imported.run)} download />}
                            nativeButton={false}
                        >
                            <DownloadIcon aria-hidden="true" />
                            {t.log}
                        </Button>
                    ) : undefined
                }
                more={more.length > 0 ? more : undefined}
            />
            <SyncRefusals fields={['stop', 'log']} />
            <div
                className={
                    imported ? 'grid items-start gap-4 lg:grid-cols-[minmax(0,1fr)_22rem]' : 'grid max-w-2xl gap-4'
                }
            >
                {imported ? (
                    <Card>
                        <CardHeader>
                            <CardTitle>{t.steps}</CardTitle>
                        </CardHeader>
                        <CardContent className="flex flex-col gap-4">
                            <ImportSteps steps={imported.import.steps} />
                            <DefinitionList
                                items={[
                                    { id: 'file', label: t.file, value: imported.import.file },
                                    {
                                        id: 'sha256',
                                        label: t.sha256,
                                        value: <code className="text-xs break-all">{imported.import.sha256}</code>,
                                        aside: <CopyButton text={imported.import.sha256} label={t.sha256} iconOnly />,
                                    },
                                    {
                                        id: 'lane',
                                        label: t.lane,
                                        value: messages.sync.lanes[imported.import.lane] ?? imported.import.lane,
                                    },
                                    {
                                        id: 'run',
                                        label: t.imported,
                                        value: (
                                            <AppLink
                                                href={runHref(imported.run)}
                                                className="underline underline-offset-4"
                                            >
                                                {format.moment(imported.started)}
                                            </AppLink>
                                        ),
                                    },
                                ]}
                            />
                        </CardContent>
                    </Card>
                ) : null}
                <Card>
                    <CardHeader>
                        <CardTitle>{t.details}</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <DefinitionList
                            items={[
                                {
                                    id: 'system',
                                    label: t.system,
                                    value: (
                                        <span className="flex flex-col gap-0.5">
                                            <span>{release.systemName ?? release.system}</span>
                                            {release.systemName ? (
                                                <span className="text-xs break-all text-muted-foreground">
                                                    {release.system}
                                                </span>
                                            ) : null}
                                        </span>
                                    ),
                                },
                                { id: 'version', label: t.version, value: release.version ?? '–' },
                                { id: 'released', label: t.released, value: released ?? '–' },
                                { id: 'name', label: t.name, value: <code className="text-xs">{release.name}</code> },
                                { id: 'size', label: t.size, value: size },
                                { id: 'others', label: t.others, value: format.number(release.others) },
                                ...(imported ? [] : [{ id: 'imported', label: t.imported, value: t.notImported }]),
                            ]}
                        />
                    </CardContent>
                </Card>
            </div>
            {canSync ? <StopDialog release={release} open={stopping} onOpenChange={setStopping} /> : null}
        </>
    );
}

/** A served release's page. */
export default function ReleasePage({ name, release }: Readonly<Props>) {
    return (
        <>
            <Head title={release.state === 'ready' ? titleOf(release.value) : name} />
            {release.state === 'failed' ? (
                <FailureNote failure={release.failure} />
            ) : (
                <ReleaseView release={release.value} />
            )}
        </>
    );
}

ReleasePage.layout = (props: Readonly<Props>): FrameProps => ({
    crumbs: [
        { nav: 'releases', href: '/releases' },
        { title: props.release.state === 'ready' ? titleOf(props.release.value) : props.name },
    ],
});
