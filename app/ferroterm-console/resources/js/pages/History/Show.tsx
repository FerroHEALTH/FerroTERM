// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    Badge,
    Button,
    Card,
    CardAction,
    CardContent,
    CardDescription,
    CardHeader,
    CardTitle,
    ConfirmDialog,
    EmptyState,
    Item,
    ItemContent,
    ItemTitle,
    PageHeader,
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
    useFormat,
} from '@ferrohealth/ui';
import { Head, router, usePage } from '@inertiajs/react';
import { GitCompareIcon, HistoryIcon, TriangleAlertIcon } from 'lucide-react';
import { useState } from 'react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { historyHref, valueSetHref, type ResourceType } from '@/lib/value-sets';
import type { FrameProps } from '@/types/global';
import type { Part } from '@/types/view';

type Interaction = 'create' | 'update' | 'delete';

/** One element two versions disagree about (`view::history::DifferenceRow`). */
type Difference = { path: string; change: 'added' | 'removed' | 'changed'; before: string; after: string };

/** What a comparison came to (`view::history::ComparisonView`). */
type Comparison = { state: 'unasked' } | { state: 'unread' } | { state: 'differences'; rows: Difference[] };

/** One resource's history (`view::history::ResourceHistory`). */
type ResourceHistory = {
    resourceType: ResourceType;
    id: string;
    name: string;
    support: 'History' | 'VersionRead' | 'Neither';
    current: string;
    versions: { id: string; when: string | null; interaction: Interaction | null }[];
    truncated: boolean;
    chosen: string | null;
    comparison: Comparison;
};

type Props = { resourceType: ResourceType; id: string; history: Part<ResourceHistory> };

/** The revisions of one resource, newest first, each one a link that compares it with the current. */
function Versions({ history }: Readonly<{ history: ResourceHistory }>) {
    const t = useConsoleMessages().history;
    const format = useFormat();
    return (
        <Table>
            <TableCaption className="sr-only">{t.versions}</TableCaption>
            <TableHeader>
                <TableRow>
                    <TableHead>{t.revision}</TableHead>
                    <TableHead>{t.when}</TableHead>
                    <TableHead>{t.interaction}</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                {history.versions.map((version) => {
                    const chosen = version.id === history.chosen;
                    const current = version.id === history.current;
                    return (
                        <TableRow key={version.id} data-state={chosen ? 'selected' : undefined}>
                            <TableCell>
                                {current ? (
                                    <span className="flex items-center gap-2 font-medium">
                                        v{version.id}
                                        <Badge variant="secondary">{t.current}</Badge>
                                    </span>
                                ) : (
                                    <AppLink
                                        href={historyHref(history.resourceType, history.id, version.id)}
                                        aria-current={chosen ? 'page' : undefined}
                                        aria-label={t.compare(version.id)}
                                        className="font-medium underline-offset-4 hover:underline"
                                    >
                                        v{version.id}
                                    </AppLink>
                                )}
                            </TableCell>
                            <TableCell>{version.when ? format.moment(version.when) : '–'}</TableCell>
                            <TableCell>{version.interaction ? t.interactions[version.interaction] : '–'}</TableCell>
                        </TableRow>
                    );
                })}
            </TableBody>
        </Table>
    );
}

/** The elements the chosen revision and the current disagree about. */
function Differences({ rows }: Readonly<{ rows: Difference[] }>) {
    const t = useConsoleMessages().history;
    return (
        <Table>
            <TableCaption className="sr-only">{t.change}</TableCaption>
            <TableHeader>
                <TableRow>
                    <TableHead>{t.path}</TableHead>
                    <TableHead>{t.change}</TableHead>
                    <TableHead>{t.before}</TableHead>
                    <TableHead>{t.after}</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                {rows.map((row) => (
                    <TableRow key={`${row.path}-${row.change}`}>
                        <TableCell className="max-w-56 break-all font-mono text-xs">{row.path}</TableCell>
                        <TableCell>
                            <Badge variant={row.change === 'changed' ? 'secondary' : 'outline'}>
                                {t.changes[row.change]}
                            </Badge>
                        </TableCell>
                        <TableCell className="max-w-64 break-words font-mono text-xs text-muted-foreground">
                            {row.before || '–'}
                        </TableCell>
                        <TableCell className="max-w-64 break-words font-mono text-xs">{row.after || '–'}</TableCell>
                    </TableRow>
                ))}
            </TableBody>
        </Table>
    );
}

/** The restore of the chosen revision: it asks before it writes a new version. */
function Restore({ history, chosen }: Readonly<{ history: ResourceHistory; chosen: string }>) {
    const t = useConsoleMessages().history;
    const [open, setOpen] = useState(false);
    const [processing, setProcessing] = useState(false);
    return (
        <>
            <Button variant="outline" size="sm" onClick={() => setOpen(true)}>
                <HistoryIcon aria-hidden="true" />
                {t.restore(chosen)}
            </Button>
            <ConfirmDialog
                open={open}
                onOpenChange={setOpen}
                title={t.restoreTitle(chosen)}
                description={t.restoreLine(history.current)}
                confirmLabel={t.restore(chosen)}
                processing={processing}
                onConfirm={() =>
                    router.post(
                        '/history/restore',
                        { type: history.resourceType, id: history.id, at: chosen, current: history.current },
                        {
                            preserveScroll: true,
                            onStart: () => setProcessing(true),
                            onFinish: () => {
                                setProcessing(false);
                                setOpen(false);
                            },
                        },
                    )
                }
            />
        </>
    );
}

/** One resource's history and the comparison of a revision with the current. */
function HistoryView({ history }: Readonly<{ history: ResourceHistory }>) {
    const t = useConsoleMessages().history;
    const page = usePage();
    const errors = page.props.errors as Record<string, string | undefined>;
    const abilities = page.props.reader?.abilities;
    const mayChange =
        (history.resourceType === 'ValueSet' && abilities?.editValueSets === true) ||
        (history.resourceType === 'CodeSystem' && abilities?.editCodeSystems === true) ||
        (history.resourceType === 'ConceptMap' && abilities?.editConceptMaps === true);
    const chosen = history.chosen;
    const comparison = history.comparison;
    return (
        <>
            <PageHeader
                title={t.resourceTitle(history.name)}
                description={t.resourceLine(history.truncated)}
                secondary={
                    history.resourceType === 'ValueSet' ? (
                        <Button
                            variant="outline"
                            render={<AppLink href={valueSetHref(history.id)} />}
                            nativeButton={false}
                        >
                            {t.open(history.resourceType)}
                        </Button>
                    ) : undefined
                }
            />
            {'conflict' in errors ? (
                <Item role="alert" variant="outline" className="border-destructive/50 bg-destructive/5">
                    <TriangleAlertIcon className="size-5 text-destructive" aria-hidden="true" />
                    <ItemContent>
                        <ItemTitle>{t.conflict}</ItemTitle>
                    </ItemContent>
                </Item>
            ) : null}
            {errors.restore ? (
                <Item role="alert" variant="outline" className="border-destructive/50 bg-destructive/5">
                    <TriangleAlertIcon className="size-5 text-destructive" aria-hidden="true" />
                    <ItemContent>
                        <ItemTitle>{t.refused(errors.restore)}</ItemTitle>
                    </ItemContent>
                </Item>
            ) : null}
            {history.support === 'Neither' ? (
                <EmptyState icon={<HistoryIcon aria-hidden="true" />} title={t.noSupport} />
            ) : (
                <div className="grid items-start gap-4 lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
                    <Card>
                        <CardHeader>
                            <CardTitle>{t.versions}</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <Versions history={history} />
                        </CardContent>
                    </Card>
                    <Card>
                        <CardHeader>
                            <CardTitle>{chosen ? t.compared(chosen, history.current) : t.change}</CardTitle>
                            {comparison.state === 'differences' ? (
                                <CardDescription>{t.differ(comparison.rows.length)}</CardDescription>
                            ) : null}
                            {chosen && mayChange ? (
                                <CardAction>
                                    <Restore history={history} chosen={chosen} />
                                </CardAction>
                            ) : null}
                        </CardHeader>
                        <CardContent>
                            {comparison.state === 'differences' ? (
                                comparison.rows.length > 0 ? (
                                    <Differences rows={comparison.rows} />
                                ) : null
                            ) : (
                                <EmptyState
                                    icon={<GitCompareIcon aria-hidden="true" />}
                                    title={comparison.state === 'unread' ? t.unread : t.unasked}
                                />
                            )}
                        </CardContent>
                    </Card>
                </div>
            )}
        </>
    );
}

/** A resource's history. */
export default function ResourceHistoryPage({ id, history }: Readonly<Props>) {
    const t = useConsoleMessages().history;
    const name = history.state === 'ready' ? history.value.name : id;
    return (
        <>
            <Head title={t.resourceTitle(name)} />
            {history.state === 'failed' ? (
                <FailureNote failure={history.failure} />
            ) : (
                <HistoryView history={history.value} />
            )}
        </>
    );
}

ResourceHistoryPage.layout = ({ resourceType, id, history }: Props): FrameProps => ({
    crumbs: [
        { nav: 'history', href: '/history' },
        { title: history.state === 'ready' ? history.value.name : id, href: historyHref(resourceType, id) },
    ],
});
