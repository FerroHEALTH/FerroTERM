// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    Badge,
    Button,
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    CopyButton,
    DataTable,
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
    type DataTableColumn,
    type Definition,
} from '@ferrohealth/ui';
import { Head, usePage } from '@inertiajs/react';
import { BracesIcon, ListIcon } from 'lucide-react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { SOURCE_TONES, codeSystemEditHref, codeSystemHref, hierarchyHref } from '@/lib/code-systems';
import type { FrameProps } from '@/types/global';
import type { Part, Source } from '@/types/view';

/** What the published `CodeSystem` states (`view::code_system::Details`). */
type Details = {
    version: string | null;
    status: string | null;
    publisher: string | null;
    date: string | null;
    content: string | null;
    hierarchyMeaning: string | null;
    caseSensitive: boolean | null;
    compositional: boolean | null;
    versionNeeded: boolean | null;
    experimental: boolean | null;
    supplements: string | null;
    count: number | null;
};

/** One served version (`view::code_system::Edition`). */
type Edition = {
    code: string | null;
    isDefault: boolean;
    artifact: string | null;
    release: string | null;
    languages: string[];
    filters: { code: string; operators: string[] }[];
    properties: string[];
};

/** One declared property (`view::code_system::Property`). */
type Property = { code: string | null; type: string | null; description: string | null; uri: string | null };

/** A code system's page (`view::code_system::CodeSystemPage`). */
type CodeSystem = {
    url: string;
    name: string;
    description: string | null;
    source: Source;
    details: Details;
    editions: Edition[];
    properties: Property[];
    json: string | null;
};

type Props = { url: string; codeSystem: Part<CodeSystem> };

/** The words of a list, or a dash for none. */
function listed(values: readonly string[]): string {
    return values.length > 0 ? values.join(', ') : '–';
}

/** The served versions, each with the index it was read from and what it answers; the rest behind the View menu. */
function Editions({ editions }: Readonly<{ editions: Edition[] }>) {
    const t = useConsoleMessages().codeSystems;
    const columns: DataTableColumn<Edition>[] = [
        {
            id: 'edition',
            header: t.edition,
            enableSorting: false,
            cell: ({ row }) => (
                <span className="flex flex-wrap items-center gap-2">
                    <code className="text-xs">{row.original.code ?? '–'}</code>
                    {row.original.isDefault ? <Badge variant="secondary">{t.defaultEdition}</Badge> : null}
                </span>
            ),
        },
        {
            id: 'index',
            header: t.index,
            enableSorting: false,
            cell: ({ row }) => (
                <>
                    {row.original.artifact ?? '–'}
                    {row.original.release ? (
                        <span className="block text-xs text-muted-foreground">{row.original.release}</span>
                    ) : null}
                </>
            ),
        },
        {
            id: 'languages',
            header: t.languages,
            enableSorting: false,
            cell: ({ row }) => listed(row.original.languages),
        },
        {
            id: 'filters',
            header: t.filters,
            enableSorting: false,
            cell: ({ row }) =>
                row.original.filters.length > 0
                    ? row.original.filters.map((filter) => (
                          <span key={filter.code} className="block">
                              <code className="text-xs">{filter.code}</code>{' '}
                              <span className="text-xs text-muted-foreground">{filter.operators.join(' ')}</span>
                          </span>
                      ))
                    : '–',
        },
        {
            id: 'lookup',
            header: t.lookup,
            enableSorting: false,
            cell: ({ row }) => <span className="whitespace-normal">{listed(row.original.properties)}</span>,
        },
    ];
    return (
        <DataTable<Edition>
            caption={t.editions}
            columns={columns}
            rows={editions}
            rowId={(edition) => edition.code ?? ''}
            page={{ index: 0, size: 100, total: editions.length }}
            sorting={[]}
            onPageChange={() => undefined}
            onSortingChange={() => undefined}
            optionalColumns={['languages', 'filters', 'lookup']}
            empty={<EmptyState icon={<ListIcon aria-hidden="true" />} title={t.editions} />}
        />
    );
}

/** The properties the system declares for its concepts. */
function Properties({ properties }: Readonly<{ properties: Property[] }>) {
    const t = useConsoleMessages().codeSystems;
    if (properties.length === 0) {
        return <EmptyState icon={<ListIcon aria-hidden="true" />} title={t.noProperties} />;
    }
    return (
        <Table>
            <TableCaption className="sr-only">{t.tabs.properties}</TableCaption>
            <TableHeader>
                <TableRow>
                    <TableHead>{t.property}</TableHead>
                    <TableHead>{t.type}</TableHead>
                    <TableHead>{t.meaning}</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                {properties.map((property, position) => (
                    <TableRow key={property.code ?? `unnamed-${position}`}>
                        <TableCell>
                            <code className="text-xs">{property.code ?? '–'}</code>
                            {property.uri ? (
                                <span className="block text-xs text-muted-foreground">{property.uri}</span>
                            ) : null}
                        </TableCell>
                        <TableCell>{property.type ?? '–'}</TableCell>
                        <TableCell>{property.description ?? '–'}</TableCell>
                    </TableRow>
                ))}
            </TableBody>
        </Table>
    );
}

/** What the published resource states, each fact only when it states it. */
function DetailsCard({ system }: Readonly<{ system: CodeSystem }>) {
    const t = useConsoleMessages().codeSystems;
    const format = useFormat();
    const d = system.details;
    const yesNo = (value: boolean) => (value ? t.yes : t.no);
    const facts: (Definition | null)[] = [
        {
            id: 'source',
            label: t.source,
            value: <StatusBadge tone={SOURCE_TONES[system.source]}>{t.sources[system.source]}</StatusBadge>,
        },
        d.content ? { id: 'content', label: t.content, value: t.contents[d.content] ?? d.content } : null,
        d.version ? { id: 'version', label: t.version, value: d.version } : null,
        d.status ? { id: 'status', label: t.status, value: d.status } : null,
        d.publisher ? { id: 'publisher', label: t.publisher, value: d.publisher } : null,
        d.date ? { id: 'date', label: t.date, value: format.date(d.date) } : null,
        d.count === null ? null : { id: 'count', label: t.count, value: format.number(d.count) },
        d.hierarchyMeaning ? { id: 'hierarchy', label: t.hierarchyMeaning, value: d.hierarchyMeaning } : null,
        d.caseSensitive === null ? null : { id: 'case', label: t.caseSensitive, value: yesNo(d.caseSensitive) },
        d.compositional === null ? null : { id: 'grammar', label: t.compositional, value: yesNo(d.compositional) },
        d.versionNeeded === null ? null : { id: 'needed', label: t.versionNeeded, value: yesNo(d.versionNeeded) },
        d.experimental === null ? null : { id: 'experimental', label: t.experimental, value: yesNo(d.experimental) },
        d.supplements ? { id: 'supplements', label: t.supplements, value: <code>{d.supplements}</code> } : null,
    ];
    return (
        <Card>
            <CardHeader>
                <CardTitle>{t.details}</CardTitle>
            </CardHeader>
            <CardContent>
                <DefinitionList items={facts.filter((fact): fact is Definition => fact !== null)} />
            </CardContent>
        </Card>
    );
}

/** One code system: its served versions, its properties and its JSON beside its details. */
function CodeSystemView({ system }: Readonly<{ system: CodeSystem }>) {
    const t = useConsoleMessages().codeSystems;
    const { reader } = usePage().props;
    const editable = system.source === 'stored' && reader?.abilities.editCodeSystems === true;
    return (
        <>
            <PageHeader
                title={system.name}
                description={
                    <span className="flex flex-col gap-1">
                        <code className="text-xs">{system.url}</code>
                        {system.description ? <span>{system.description}</span> : null}
                    </span>
                }
                primary={
                    <Button render={<AppLink href={hierarchyHref(system.url)} />} nativeButton={false}>
                        {t.browse}
                    </Button>
                }
                secondary={
                    <>
                        <CopyButton text={system.url} label={t.copyCanonical} />
                        {editable ? (
                            <Button
                                variant="outline"
                                render={<AppLink href={codeSystemEditHref(system.url)} />}
                                nativeButton={false}
                            >
                                {t.edit}
                            </Button>
                        ) : null}
                    </>
                }
            />
            <div className="grid items-start gap-4 lg:grid-cols-[minmax(0,1fr)_20rem]">
                <Tabs defaultValue="versions">
                    <TabsList aria-label={t.tabs.label}>
                        <TabsTrigger value="versions">{t.tabs.versions}</TabsTrigger>
                        <TabsTrigger value="properties">{t.tabs.properties}</TabsTrigger>
                        <TabsTrigger value="json">{t.tabs.json}</TabsTrigger>
                    </TabsList>
                    <TabsContent value="versions">
                        <Card>
                            <CardContent>
                                <Editions editions={system.editions} />
                            </CardContent>
                        </Card>
                    </TabsContent>
                    <TabsContent value="properties">
                        <Card>
                            <CardContent>
                                <Properties properties={system.properties} />
                            </CardContent>
                        </Card>
                    </TabsContent>
                    <TabsContent value="json">
                        <Card>
                            <CardContent>
                                {system.json ? (
                                    <pre
                                        tabIndex={0}
                                        aria-label={t.tabs.json}
                                        className="max-h-[36rem] overflow-auto rounded-md bg-muted p-3 text-xs"
                                    >
                                        {system.json}
                                    </pre>
                                ) : (
                                    <EmptyState icon={<BracesIcon aria-hidden="true" />} title={t.noJson} />
                                )}
                            </CardContent>
                        </Card>
                    </TabsContent>
                </Tabs>
                <DetailsCard system={system} />
            </div>
            {system.source === 'stored' ? null : <p className="text-sm text-muted-foreground">{t.readOnly}</p>}
        </>
    );
}

/** A code system's page. */
export default function CodeSystemPage({ url, codeSystem }: Readonly<Props>) {
    const name = codeSystem.state === 'ready' ? codeSystem.value.name : url;
    return (
        <>
            <Head title={name} />
            {codeSystem.state === 'failed' ? (
                <FailureNote failure={codeSystem.failure} />
            ) : (
                <CodeSystemView system={codeSystem.value} />
            )}
        </>
    );
}

CodeSystemPage.layout = ({ url, codeSystem }: Props): FrameProps => ({
    crumbs: [
        { nav: 'codeSystems', href: '/code-systems' },
        { title: codeSystem.state === 'ready' ? codeSystem.value.name : url, href: codeSystemHref(url) },
    ],
});
