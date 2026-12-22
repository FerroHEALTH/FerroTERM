// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    Alert,
    AlertTitle,
    AppLink,
    Button,
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    ConfirmDialog,
    DefinitionList,
    PageHeader,
    StatusBadge,
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
    type MenuAction,
} from '@ferrohealth/ui';
import { Head, router, usePage } from '@inertiajs/react';
import { TriangleAlertIcon } from 'lucide-react';
import { useState } from 'react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { fill } from '@/lib/format';
import type { FrameProps } from '@/types/global';
import type { FhirVersion, Part } from '@/types/view';

/** What one root's `CapabilityStatement` says (`view::server::RootFacts`). */
type RootFacts = { fhirVersion: string | null; software: string | null; operations: number };

/** One FHIR root (`http::handlers::server::Root`). */
type Root = { version: FhirVersion; path: string; metadata: string; facts: Part<RootFacts> };

type Props = {
    roots: Root[];
    health: number | null;
    releases: Part<{ served: number; staged: number }>;
};

/** The roots the server answers on, one row each; a root that did not answer says so in its row. */
function Roots({ roots }: Readonly<{ roots: Root[] }>) {
    const t = useConsoleMessages().server;
    return (
        <Card>
            <CardHeader>
                <CardTitle>{t.roots}</CardTitle>
            </CardHeader>
            <CardContent>
                <Table>
                    <TableCaption className="sr-only">{t.roots}</TableCaption>
                    <TableHeader>
                        <TableRow>
                            <TableHead>{t.root}</TableHead>
                            <TableHead>{t.path}</TableHead>
                            <TableHead>{t.fhir}</TableHead>
                            <TableHead>{t.status}</TableHead>
                            <TableHead>{t.operations}</TableHead>
                            <TableHead>{t.software}</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {roots.map((root) => (
                            <TableRow key={root.version}>
                                <TableCell className="font-medium">{root.version}</TableCell>
                                <TableCell>
                                    <AppLink
                                        href={root.metadata}
                                        className="font-mono text-sm underline-offset-4 hover:underline"
                                        aria-label={fill(t.statement, { path: root.path })}
                                    >
                                        {root.path}
                                    </AppLink>
                                </TableCell>
                                <TableCell>
                                    {root.facts.state === 'ready' ? (root.facts.value.fhirVersion ?? '–') : '–'}
                                </TableCell>
                                <TableCell oneLine>
                                    {root.facts.state === 'ready' ? (
                                        <StatusBadge tone="ok">{t.answers}</StatusBadge>
                                    ) : (
                                        <StatusBadge tone="bad">
                                            {root.facts.failure.status
                                                ? `${t.unanswered} (${root.facts.failure.status})`
                                                : t.unanswered}
                                        </StatusBadge>
                                    )}
                                </TableCell>
                                <TableCell oneLine className="tabular-nums">
                                    {root.facts.state === 'ready' ? root.facts.value.operations : '–'}
                                </TableCell>
                                <TableCell>
                                    {root.facts.state === 'ready' ? (root.facts.value.software ?? '–') : '–'}
                                </TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                </Table>
            </CardContent>
        </Card>
    );
}

/** The health route's answer and what the sync service says the server serves. */
function Health({ health, releases }: Readonly<{ health: number | null; releases: Props['releases'] }>) {
    const t = useConsoleMessages().server;
    const up = health !== null && health >= 200 && health < 300;
    return (
        <div className="grid gap-4 md:grid-cols-2">
            <Card>
                <CardHeader>
                    <CardTitle>{t.health}</CardTitle>
                </CardHeader>
                <CardContent>
                    <DefinitionList
                        items={[
                            {
                                id: 'route',
                                label: t.healthRoute,
                                value: <StatusBadge tone={up ? 'ok' : 'bad'}>{up ? t.up : t.down}</StatusBadge>,
                            },
                            { id: 'status', label: t.httpStatus, value: health === null ? '–' : String(health) },
                        ]}
                    />
                </CardContent>
            </Card>
            <Card>
                <CardHeader>
                    <CardTitle>{t.served}</CardTitle>
                </CardHeader>
                <CardContent>
                    {releases.state === 'failed' ? (
                        <FailureNote failure={releases.failure} />
                    ) : (
                        <DefinitionList
                            items={[
                                {
                                    id: 'served',
                                    label: t.releasesServed,
                                    value: <AppLink href="/releases">{releases.value.served}</AppLink>,
                                },
                                { id: 'staged', label: t.staged, value: String(releases.value.staged) },
                            ]}
                        />
                    )}
                </CardContent>
            </Card>
        </div>
    );
}

/** The server: its FHIR roots, its health, what it serves and the reload of the served set. */
export default function Server({ roots, health, releases }: Readonly<Props>) {
    const t = useConsoleMessages().server;
    const page = usePage();
    const reader = page.props.reader;
    const errors = page.props.errors as Record<string, string | undefined>;
    const canReload = reader?.abilities.admin === true;
    const [asking, setAsking] = useState(false);
    const [reloading, setReloading] = useState(false);
    const more: MenuAction[] = [
        { id: 'usage', label: t.usage, href: '/usage' },
        { id: 'audit', label: t.audit, href: '/audit' },
        { id: 'releases', label: t.releases, href: '/releases' },
    ];
    return (
        <>
            <Head title={t.title} />
            <PageHeader
                title={t.title}
                description={t.description}
                primary={canReload ? <Button onClick={() => setAsking(true)}>{t.reload}</Button> : undefined}
                more={more}
            />
            {errors.reload ? (
                <Alert variant="destructive">
                    <TriangleAlertIcon aria-hidden="true" />
                    <AlertTitle>{t.reloadRefused(errors.reload)}</AlertTitle>
                </Alert>
            ) : null}
            <Roots roots={roots} />
            <Health health={health} releases={releases} />
            <ConfirmDialog
                open={asking}
                onOpenChange={setAsking}
                title={t.reloadTitle}
                description={t.reloadLine}
                confirmLabel={t.reloadConfirm}
                processing={reloading}
                onConfirm={() =>
                    router.post(
                        '/server/reload',
                        {},
                        {
                            onStart: () => setReloading(true),
                            onFinish: () => {
                                setReloading(false);
                                setAsking(false);
                            },
                        },
                    )
                }
            />
        </>
    );
}

Server.layout = (): FrameProps => ({ crumbs: [{ nav: 'serverPage' }] });
