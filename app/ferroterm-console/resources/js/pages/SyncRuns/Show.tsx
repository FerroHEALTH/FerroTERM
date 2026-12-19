// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    Alert,
    AlertDescription,
    AlertTitle,
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    CopyButton,
    DefinitionList,
    EmptyState,
    PageHeader,
    StatusBadge,
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
    Tabs,
    TabsContent,
    TabsList,
    TabsTrigger,
    useFormat,
    useLocale,
    type MenuAction,
} from '@ferrohealth/ui';
import { Head, usePage, usePoll } from '@inertiajs/react';
import { CircleCheckIcon, InfoIcon, TriangleAlertIcon } from 'lucide-react';

import { FailureNote } from '@/components/FailureNote';
import { ActivateStaged, CancelBuild, ImportSteps, SyncRefusals } from '@/components/SyncParts';
import { useConsoleMessages } from '@/lang';
import { byteSize } from '@/lib/format';
import { OUTCOME_TONES, logHref, type ImportView, type RunOutcome, type Trigger } from '@/lib/sync';
import type { FrameProps } from '@/types/global';
import type { Part } from '@/types/view';

type TakenState = 'served' | 'staged' | 'failed' | 'notServed';

/** One entry the run took (`view::sync::TakenRow`). */
type Taken = {
    key: string;
    title: string;
    version: string;
    origin: string;
    bytes: number;
    state: TakenState;
    error: string | null;
};

/** One local code the release changed (`view::sync::FindingRow`). */
type Finding = {
    key: number;
    resource: string;
    system: string;
    systemName: string | null;
    code: string;
    kind: string;
};

/** A run's page (`view::sync::RunPage`). */
type Run = {
    id: string;
    trigger: Trigger;
    outcome: RunOutcome;
    started: string;
    finished: string;
    durationMs: number;
    taken: Taken[];
    seen: number;
    skipped: number;
    notSubscribed: number;
    removed: number;
    import: ImportView | null;
    stopped: string | null;
    activation: { mode: string; activated: number; staged: number; rolledBack: boolean; error: string | null };
    findings: Finding[];
    errors: string[];
    json: string;
};

type Props = { id: string; run: Part<Run>; staged: Part<number> };

/** How often the page of a running import asks for it again. */
const FOLLOW_MS = 2000;

const TAKEN_TONES = { served: 'ok', staged: 'warn', failed: 'bad', notServed: 'bad' } as const;

const FINDING_TONES: Record<string, 'bad' | 'warn'> = { absent: 'bad', inactive: 'warn', 'outside-value-set': 'warn' };

/** The entries the run took, where each one stands, and what it left behind. */
function Summary({ run }: Readonly<{ run: Run }>) {
    const messages = useConsoleMessages();
    const t = messages.syncRun;
    const locale = useLocale();
    return (
        <div className="flex flex-col gap-4">
            {run.import ? <ImportCard run={run} importView={run.import} /> : null}
            {run.stopped ? <p className="text-sm">{t.stopped(run.stopped)}</p> : null}
            {run.activation.error || run.activation.rolledBack ? (
                <Alert variant="destructive">
                    <TriangleAlertIcon aria-hidden="true" />
                    <AlertTitle>{run.activation.rolledBack ? t.rolledBack : t.activationFailed}</AlertTitle>
                    {run.activation.error ? <AlertDescription>{run.activation.error}</AlertDescription> : null}
                </Alert>
            ) : null}
            {run.import === null && run.stopped === null ? (
                <Card>
                    <CardHeader>
                        <CardTitle>{t.taken}</CardTitle>
                    </CardHeader>
                    <CardContent className="flex flex-col gap-3">
                        {run.taken.length === 0 ? (
                            <p className="text-sm text-muted-foreground">{t.noneTaken}</p>
                        ) : (
                            <Table>
                                <TableCaption className="sr-only">{t.takenCaption}</TableCaption>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>{t.item}</TableHead>
                                        <TableHead>{t.origin}</TableHead>
                                        <TableHead>{t.size}</TableHead>
                                        <TableHead>{t.state}</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {run.taken.map((taken) => (
                                        <TableRow key={taken.key}>
                                            <TableCell>
                                                <span className="flex flex-col gap-0.5">
                                                    <span className="font-medium">
                                                        {taken.title} {taken.version}
                                                    </span>
                                                    {taken.error ? (
                                                        <span className="text-xs text-destructive">{taken.error}</span>
                                                    ) : null}
                                                </span>
                                            </TableCell>
                                            <TableCell>{t.origins[taken.origin] ?? taken.origin}</TableCell>
                                            <TableCell className="tabular-nums">
                                                {byteSize(locale, taken.bytes)}
                                            </TableCell>
                                            <TableCell>
                                                <StatusBadge tone={TAKEN_TONES[taken.state]}>
                                                    {t.takenStates[taken.state] ?? taken.state}
                                                </StatusBadge>
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        )}
                        <p className="text-sm text-muted-foreground">
                            {t.leftBehind(run.skipped, run.notSubscribed, run.removed)}
                        </p>
                    </CardContent>
                </Card>
            ) : null}
        </div>
    );
}

/** The import a run performs: its steps and the file it read. */
function ImportCard({ run, importView }: Readonly<{ run: Run; importView: ImportView }>) {
    const messages = useConsoleMessages();
    const t = messages.syncRun;
    const locale = useLocale();
    return (
        <div className="grid items-start gap-4 lg:grid-cols-[minmax(0,1fr)_22rem]">
            <Card>
                <CardHeader>
                    <CardTitle>{t.import}</CardTitle>
                </CardHeader>
                <CardContent className="flex flex-col gap-3">
                    {run.outcome === 'running' ? <p className="text-sm text-muted-foreground">{t.following}</p> : null}
                    <ImportSteps steps={importView.steps} />
                </CardContent>
            </Card>
            <Card>
                <CardContent>
                    <DefinitionList
                        items={[
                            {
                                id: 'file',
                                label: t.file,
                                value: `${importView.file} · ${byteSize(locale, importView.bytes)}`,
                            },
                            {
                                id: 'sha256',
                                label: t.sha256,
                                value: <code className="text-xs break-all">{importView.sha256}</code>,
                                aside: <CopyButton text={importView.sha256} label={t.sha256} iconOnly />,
                            },
                            {
                                id: 'lane',
                                label: t.lane,
                                value: messages.sync.lanes[importView.lane] ?? importView.lane,
                            },
                            {
                                id: 'when',
                                label: t.when,
                                value: messages.sync.whens[importView.when] ?? importView.when,
                            },
                            ...(importView.release
                                ? [
                                      {
                                          id: 'release',
                                          label: t.served,
                                          value: <code className="text-xs">{importView.release}</code>,
                                      },
                                  ]
                                : []),
                        ]}
                    />
                </CardContent>
            </Card>
        </div>
    );
}

/** The local codes the release the run activated changed. */
function Findings({ run }: Readonly<{ run: Run }>) {
    const t = useConsoleMessages().syncRun;
    if (run.findings.length === 0) {
        return (
            <EmptyState
                icon={<CircleCheckIcon aria-hidden="true" />}
                title={t.noFindings}
                description={t.noFindingsLine}
            />
        );
    }
    return (
        <div className="flex flex-col gap-4">
            <Alert>
                <InfoIcon aria-hidden="true" />
                <AlertTitle>{t.findingsLine(run.findings.length)}</AlertTitle>
            </Alert>
            <Table>
                <TableCaption className="sr-only">{t.findingsCaption}</TableCaption>
                <TableHeader>
                    <TableRow>
                        <TableHead>{t.resource}</TableHead>
                        <TableHead>{t.code}</TableHead>
                        <TableHead>{t.system}</TableHead>
                        <TableHead>{t.finding}</TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    {run.findings.map((finding) => (
                        <TableRow key={finding.key}>
                            <TableCell className="break-all">{finding.resource}</TableCell>
                            <TableCell>
                                <code className="text-xs">{finding.code}</code>
                            </TableCell>
                            <TableCell>{finding.systemName ?? finding.system}</TableCell>
                            <TableCell>
                                <StatusBadge tone={FINDING_TONES[finding.kind] ?? 'warn'}>
                                    {t.kinds[finding.kind] ?? finding.kind}
                                </StatusBadge>
                            </TableCell>
                        </TableRow>
                    ))}
                </TableBody>
            </Table>
        </div>
    );
}

/** Everything that went wrong in the run. */
function Errors({ run }: Readonly<{ run: Run }>) {
    const t = useConsoleMessages().syncRun;
    if (run.errors.length === 0) {
        return (
            <EmptyState icon={<CircleCheckIcon aria-hidden="true" />} title={t.noErrors} description={t.noErrorsLine} />
        );
    }
    return (
        <ul aria-label={t.errorsLabel} className="flex flex-col gap-2">
            {run.errors.map((error, index) => (
                <li key={`${index}-${error}`}>
                    <Alert variant="destructive">
                        <TriangleAlertIcon aria-hidden="true" />
                        <AlertTitle className="line-clamp-none">{error}</AlertTitle>
                    </Alert>
                </li>
            ))}
        </ul>
    );
}

/** One run: its outcome, its steps or what it took, its findings and its errors. */
function RunView({ run, staged }: Readonly<{ run: Run; staged: Part<number> }>) {
    const messages = useConsoleMessages();
    const t = messages.syncRun;
    const format = useFormat();
    const { reader } = usePage().props;
    const canSync = reader?.abilities.sync === true;
    const running = run.outcome === 'running';
    const waiting = staged.state === 'ready' ? staged.value : 0;
    const more: MenuAction[] = [
        { id: 'record', label: t.record, href: `/sync-run/record?${new URLSearchParams({ id: run.id })}` },
        ...(run.import ? [{ id: 'log', label: t.log, href: logHref(run.id) }] : []),
    ];
    return (
        <>
            <PageHeader
                title={t.title(format.moment(run.started))}
                description={
                    <span className="flex flex-wrap items-center gap-x-3 gap-y-1">
                        <StatusBadge tone={OUTCOME_TONES[run.outcome]}>
                            {messages.sync.outcomes[run.outcome] ?? run.outcome}
                        </StatusBadge>
                        <span>
                            {t.meta(
                                messages.sync.triggers[run.trigger] ?? run.trigger,
                                format.duration(Math.round(run.durationMs / 1000)),
                            )}
                        </span>
                    </span>
                }
                primary={
                    canSync && running ? (
                        <CancelBuild id={run.id} variant="destructive" />
                    ) : canSync && waiting > 0 ? (
                        <ActivateStaged staged={waiting} />
                    ) : undefined
                }
                more={more}
            />
            <SyncRefusals fields={['cancel', 'activate', 'log', 'record']} />
            <Tabs defaultValue="summary">
                <TabsList aria-label={t.tabs.label}>
                    <TabsTrigger value="summary">{t.tabs.summary}</TabsTrigger>
                    <TabsTrigger value="findings">{`${t.tabs.findings} ${run.findings.length}`}</TabsTrigger>
                    <TabsTrigger value="errors">{`${t.tabs.errors} ${run.errors.length}`}</TabsTrigger>
                </TabsList>
                <TabsContent value="summary" className="pt-2">
                    <Summary run={run} />
                </TabsContent>
                <TabsContent value="findings" className="pt-2">
                    <Findings run={run} />
                </TabsContent>
                <TabsContent value="errors" className="pt-2">
                    <Errors run={run} />
                </TabsContent>
            </Tabs>
        </>
    );
}

/** A run's page, which follows a running import until it ends. */
export default function SyncRunPage({ id, run, staged }: Readonly<Props>) {
    const t = useConsoleMessages().syncRun;
    const format = useFormat();
    const running = run.state === 'ready' && run.value.outcome === 'running';
    usePoll(FOLLOW_MS, { only: ['run', 'staged'] }, { autoStart: running });
    return (
        <>
            <Head title={run.state === 'ready' ? t.title(format.moment(run.value.started)) : id} />
            {run.state === 'failed' ? (
                <FailureNote failure={run.failure} />
            ) : (
                <RunView run={run.value} staged={staged} />
            )}
        </>
    );
}

SyncRunPage.layout = ({ id }: Props): FrameProps => ({
    crumbs: [{ nav: 'syncRuns', href: '/sync-runs' }, { title: id }],
});
