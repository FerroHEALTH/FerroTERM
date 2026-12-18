// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    CopyButton,
    EmptyState,
    PageHeader,
    StatCards,
    Table,
    TableBody,
    TableCaption,
    TableCell,
    TableHead,
    TableHeader,
    TableRow,
} from '@ferrohealth/ui';
import { Head } from '@inertiajs/react';
import { DatabaseIcon } from 'lucide-react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { codeSystemHref } from '@/lib/code-systems';
import { fill } from '@/lib/format';
import type { FhirVersion, Part } from '@/types/view';

/** One code system the server serves (`view::CodeSystemRow`). */
type CodeSystemRow = {
    url: string;
    content: string | null;
    versions: { code: string | null; isDefault: boolean }[];
};

type Props = {
    version: FhirVersion;
    codeSystems: Part<CodeSystemRow[]>;
    valueSets: Part<number | null>;
    conceptMaps: Part<number | null>;
    health: number | null;
};

/** The count a part shows: the number, or a dash when the read failed or counted nothing. */
function count(part: Part<number | null>): string {
    return part.state === 'ready' && part.value !== null ? String(part.value) : '–';
}

/** What the server serves, at the reader's FHIR version. */
export default function Overview({ version, codeSystems, valueSets, conceptMaps, health }: Readonly<Props>) {
    const t = useConsoleMessages().overview;
    const up = health !== null && health >= 200 && health < 300;
    const systems = codeSystems.state === 'ready' ? codeSystems.value : [];
    return (
        <>
            <Head title={t.title} />
            <PageHeader title={t.title} description={fill(t.description, { version })} />
            <StatCards
                stats={[
                    { id: 'code-systems', label: t.codeSystems, value: String(systems.length) },
                    { id: 'value-sets', label: t.valueSets, value: count(valueSets) },
                    { id: 'concept-maps', label: t.conceptMaps, value: count(conceptMaps) },
                    {
                        id: 'health',
                        label: t.health,
                        value: up ? t.up : t.down,
                        line: health === null ? undefined : String(health),
                    },
                ]}
            />
            <Card>
                <CardHeader>
                    <CardTitle>{t.served}</CardTitle>
                </CardHeader>
                <CardContent>
                    {codeSystems.state === 'failed' ? (
                        <FailureNote failure={codeSystems.failure} />
                    ) : systems.length === 0 ? (
                        <EmptyState icon={<DatabaseIcon aria-hidden="true" />} title={t.none} />
                    ) : (
                        <Table>
                            <TableCaption className="sr-only">{t.served}</TableCaption>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>{t.system}</TableHead>
                                    <TableHead>{t.content}</TableHead>
                                    <TableHead>{t.versions}</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {systems.map((row) => (
                                    <TableRow key={row.url}>
                                        <TableCell>
                                            <span className="flex items-center gap-1">
                                                <AppLink
                                                    href={codeSystemHref(row.url)}
                                                    className="font-mono text-sm underline-offset-4 hover:underline"
                                                >
                                                    {row.url}
                                                </AppLink>
                                                <CopyButton
                                                    iconOnly
                                                    text={row.url}
                                                    label={fill(t.copyUrl, { url: row.url })}
                                                />
                                            </span>
                                        </TableCell>
                                        <TableCell>{row.content ?? '–'}</TableCell>
                                        <TableCell>
                                            {row.versions
                                                .map((entry) =>
                                                    entry.isDefault
                                                        ? `${entry.code ?? '–'} (${t.defaultVersion})`
                                                        : (entry.code ?? '–'),
                                                )
                                                .join(', ')}
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    )}
                </CardContent>
            </Card>
        </>
    );
}
