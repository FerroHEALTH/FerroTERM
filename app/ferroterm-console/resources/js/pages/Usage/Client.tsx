// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    Button,
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    DefinitionList,
    EmptyState,
    PageHeader,
    SegmentedChoice,
    StatCards,
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
    useFormat,
} from '@ferrohealth/ui';
import { Head, router } from '@inertiajs/react';
import { ActivityIcon } from 'lucide-react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { clientHref, clientName, share, type ClientKey, type ClientRow, type OperationRow } from '@/lib/usage';
import type { FrameProps } from '@/types/global';
import type { Part } from '@/types/view';

/** One client's page (`view::usage::ClientView`). */
type ClientView = { client: ClientRow; operations: OperationRow[]; hours: number };

type Props = { client: Part<ClientView | null>; named: ClientKey; hours: number; windows: number[] };

/** The client's calls by operation group, the busiest first. */
function Operations({ operations }: Readonly<{ operations: OperationRow[] }>) {
    const messages = useConsoleMessages();
    const t = messages.client;
    const format = useFormat();
    return (
        <Card>
            <CardHeader>
                <CardTitle>{t.byOperation}</CardTitle>
            </CardHeader>
            <CardContent>
                <Table>
                    <TableCaption className="sr-only">{t.byOperation}</TableCaption>
                    <TableHeader>
                        <TableRow>
                            <TableHead>{t.operation}</TableHead>
                            <TableHead className="text-right">{t.requests}</TableHead>
                            <TableHead className="text-right">{t.refused}</TableHead>
                            <TableHead className="text-right">{t.p95}</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {operations.map((row) => (
                            <TableRow key={row.operation}>
                                <TableCell className="font-mono text-sm">
                                    {messages.usage.operations[row.operation] ?? row.operation}
                                </TableCell>
                                <TableCell oneLine className="text-right tabular-nums">
                                    {format.number(row.requests)}
                                </TableCell>
                                <TableCell oneLine className="text-right tabular-nums">
                                    {share(row.refused, row.requests)}
                                </TableCell>
                                <TableCell oneLine className="text-right tabular-nums">
                                    {row.p95Ms === null ? '–' : messages.usage.p95Value(row.p95Ms)}
                                </TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                </Table>
            </CardContent>
        </Card>
    );
}

/** What the server knows of the client beyond its counts. */
function Details({ client }: Readonly<{ client: ClientRow }>) {
    const messages = useConsoleMessages();
    const t = messages.client;
    const format = useFormat();
    return (
        <Card>
            <CardHeader>
                <CardTitle>{t.details}</CardTitle>
            </CardHeader>
            <CardContent>
                <DefinitionList
                    items={[
                        {
                            id: 'scopes',
                            label: t.scopes,
                            value: (
                                <code className="text-xs">{client.scopes.join(' ') || messages.usage.noScopes}</code>
                            ),
                        },
                        {
                            id: 'versions',
                            label: t.versions,
                            value: client.versions.map((version) => version.toUpperCase()).join(', ') || '–',
                        },
                        {
                            id: 'first',
                            label: t.firstSeen,
                            value: client.firstSeen ? format.moment(client.firstSeen) : '–',
                        },
                        {
                            id: 'last',
                            label: t.lastCall,
                            value: client.lastCall ? format.moment(client.lastCall) : '–',
                        },
                    ]}
                />
            </CardContent>
        </Card>
    );
}

/** One client's calls over the window the reader picked, by operation group. */
export default function Client({ client, named, hours, windows }: Readonly<Props>) {
    const messages = useConsoleMessages();
    const t = messages.client;
    const words = messages.usage;
    const format = useFormat();
    const name = clientName(named, words);
    const window = words.windows[hours] ?? String(hours);
    const audit = named.id === null ? '/audit' : `/audit?${new URLSearchParams({ q: named.id }).toString()}`;
    return (
        <>
            <Head title={name} />
            <PageHeader
                title={name}
                description={t.description(window)}
                secondary={
                    <Button variant="outline" render={<AppLink href={audit} />} nativeButton={false}>
                        {t.audit}
                    </Button>
                }
            >
                <SegmentedChoice
                    label={words.title}
                    name="hours"
                    choices={windows.map((value) => ({
                        value: String(value),
                        label: words.windows[value] ?? String(value),
                    }))}
                    value={String(hours)}
                    onChange={(value) => router.get(clientHref(named, Number(value)))}
                />
            </PageHeader>
            {client.state === 'failed' ? (
                <FailureNote failure={client.failure} />
            ) : client.value === null ? (
                <EmptyState icon={<ActivityIcon aria-hidden="true" />} title={t.none} description={t.noneLine} />
            ) : (
                <>
                    <StatCards
                        stats={[
                            {
                                id: 'requests',
                                label: words.requests,
                                value: format.number(client.value.client.requests),
                                line: words.perDay(
                                    format.number(Math.round(client.value.client.requests / (hours / 24))),
                                ),
                            },
                            {
                                id: 'refused',
                                label: words.refused,
                                value: share(client.value.client.refused, client.value.client.requests),
                                line: words.refusedLine(format.number(client.value.client.refused)),
                            },
                            {
                                id: 'p95',
                                label: words.p95,
                                value:
                                    client.value.client.p95Ms === null
                                        ? '–'
                                        : words.p95Value(client.value.client.p95Ms),
                                line: words.p95Line,
                            },
                        ]}
                    />
                    <div className="grid grid-cols-[minmax(0,1fr)] gap-4 lg:grid-cols-[2fr_1fr]">
                        <Operations operations={client.value.operations} />
                        <Details client={client.value.client} />
                    </div>
                </>
            )}
        </>
    );
}

Client.layout = (props: Props): FrameProps => ({
    crumbs: [{ nav: 'usage', href: '/usage' }, { title: props.named.id ?? props.named.kind }],
});
