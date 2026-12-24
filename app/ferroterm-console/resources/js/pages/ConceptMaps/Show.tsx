// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    JsonBlock,
    Alert,
    AlertTitle,
    AppLink,
    Badge,
    Button,
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    ConfirmDialog,
    CopyButton,
    DataTable,
    DataTableFacet,
    DefinitionList,
    EmptyState,
    Input,
    PageHeader,
    PageTabs,
    StatusBadge,
    useFormat,
    type DataTableColumn,
    type MenuAction,
} from '@ferrohealth/ui';
import { FlowDetailPanel, FlowView, useElkLayout, type FlowGraph } from '@ferrohealth/ui/flow';
import { Head, router, usePage } from '@inertiajs/react';
import { ArrowRightLeftIcon, DownloadIcon, ListIcon, TriangleAlertIcon, WorkflowIcon } from 'lucide-react';
import { useMemo, useState, type FormEvent } from 'react';

import { FailureNote } from '@/components/FailureNote';
import { Rules, useRelationship } from '@/components/MatchTerms';
import { useConsoleMessages } from '@/lang';
import { SOURCE_TONES, conceptHref } from '@/lib/code-systems';
import { conceptMapEditHref, conceptMapHref, translateHref } from '@/lib/concept-maps';
import { useListing } from '@/lib/listing';
import { STATUS_TONES, historyHref } from '@/lib/value-sets';
import type { FrameProps } from '@/types/global';
import { mappingLines } from '@/lib/mapping-lines';
import type { NamedValue, Part, Source, Window } from '@/types/view';

type Tab = 'mappings' | 'graph' | 'json';

/** What a group does with a code it does not name (`fhir::concept_map::Unmapped`). */
type Unmapped = { mode: string | null; code: string | null; display: string | null; canonical: string | null };

/** One group (`view::concept_map::GroupView`). */
type Group = {
    source: string | null;
    sourceName: string | null;
    target: string | null;
    targetName: string | null;
    elements: number;
    unmapped: Unmapped | null;
};

/** A concept map's page (`view::concept_map::ConceptMapPage`). */
type ConceptMap = {
    id: string;
    url: string | null;
    name: string;
    version: string | null;
    status: string | null;
    publisher: string | null;
    description: string | null;
    source: Source;
    versionId: string | null;
    sourceScope: string | null;
    targetScope: string | null;
    groups: Group[];
    mappings: number;
    unmapped: number;
    updated: string | null;
    translateSystem: string | null;
    json: string;
};

/** One mapping (`view::concept_map::MappingView`). */
type Mapping = {
    key: number;
    sourceSystem: string | null;
    sourceCode: string;
    sourceDisplay: string | null;
    relationship: string | null;
    targetSystem: string | null;
    targetName: string | null;
    targetCode: string | null;
    targetDisplay: string | null;
    comment: string | null;
    dependsOn: NamedValue[];
    products: NamedValue[];
};

/** The mappings tab (`view::concept_map::MappingsView`). */
type Mappings = { rows: Window<Mapping>; relationships: string[] };

/** One code of the graph (`view::concept_map::GraphNode`). */
type GraphNode = {
    id: string;
    side: 'source' | 'target';
    system: string | null;
    systemName: string | null;
    code: string;
    display: string | null;
};

/** One mapping of the graph (`view::concept_map::GraphEdge`). */
type GraphEdge = {
    id: string;
    source: string;
    target: string;
    relationship: string | null;
    comment: string | null;
    dependsOn: NamedValue[];
    products: NamedValue[];
};

/** The graph tab (`view::concept_map::GraphView`). */
type Graph = { nodes: GraphNode[]; edges: GraphEdge[]; shown: number; matching: number; q: string };

type Props = {
    id: string;
    conceptMap: Part<ConceptMap>;
    tab: Tab;
    relationship: string[];
    mappings: Mappings | null;
    graph: Graph | null;
};

/** The words for a relationship code in `words`, else the code. */
function relationshipWord(words: Record<string, string>, code: string | null): string {
    return code ? (words[code] ?? code) : '–';
}

/** The words for a relationship code in the page's language, else the code. */
function useRelationshipWord() {
    const words = useConsoleMessages().conceptMap.relationships;
    return (code: string | null) => relationshipWord(words, code);
}

/** What `group` does with a source code it does not name, in one line. */
function unmappedLine(unmapped: Unmapped, t: ReturnType<typeof useConsoleMessages>['conceptMap']): string {
    const words = t.unmappedRule;
    switch (unmapped.mode) {
        case 'provided':
        case 'use-source-code':
            return words.provided;
        case 'fixed':
            return words.fixed([unmapped.code ?? unmapped.canonical, unmapped.display].filter(Boolean).join(' '));
        case 'other-map':
            return words['other-map'](unmapped.canonical ?? '–');
        default:
            return unmapped.mode ?? '–';
    }
}

/** The mappings as a table, searched by source code and narrowed by relationship. */
function MappingsTable({
    map,
    mappings,
    relationship,
}: Readonly<{ map: ConceptMap; mappings: Mappings; relationship: string[] }>) {
    const messages = useConsoleMessages();
    const t = messages.conceptMap;
    const word = useRelationshipWord();
    const conditioned = useRelationship();
    const window = mappings.rows;
    const filters = { id: map.id, relationship: relationship.join(',') || undefined };
    const listing = useListing('/concept-map', window, filters, t.findSource);
    const columns: DataTableColumn<Mapping>[] = [
        {
            id: 'source',
            header: t.source,
            enableSorting: false,
            cell: ({ row }) => (
                <span className="flex flex-col gap-0.5">
                    <code className="text-xs">{row.original.sourceCode}</code>
                    {row.original.sourceDisplay ? <span>{row.original.sourceDisplay}</span> : null}
                </span>
            ),
        },
        {
            id: 'relationship',
            meta: { phone: 'under' },
            header: t.relationship,
            enableSorting: false,
            cell: ({ row }) =>
                row.original.targetCode ? (
                    <Badge variant="secondary" className="h-auto max-w-full text-left whitespace-normal">
                        {conditioned(word(row.original.relationship), row.original.dependsOn)}
                    </Badge>
                ) : (
                    <span className="text-muted-foreground">{t.noTarget}</span>
                ),
        },
        {
            id: 'target',
            meta: { phone: 'under' },
            header: t.target,
            enableSorting: false,
            cell: ({ row }) => {
                const { targetSystem, targetCode, targetDisplay } = row.original;
                if (!targetCode) return '–';
                const shown = (
                    <span className="flex flex-col gap-0.5">
                        <code className="text-xs">{targetCode}</code>
                        {targetDisplay ? <span>{targetDisplay}</span> : null}
                    </span>
                );
                return (
                    <span className="flex flex-col gap-1">
                        {targetSystem ? (
                            <AppLink
                                href={conceptHref(targetSystem, targetCode)}
                                className="underline-offset-4 hover:underline"
                            >
                                {shown}
                            </AppLink>
                        ) : (
                            shown
                        )}
                        <Rules dependsOn={row.original.dependsOn} products={row.original.products} />
                    </span>
                );
            },
        },
        {
            id: 'comment',
            meta: { phone: 'hide' },
            header: t.comment,
            enableSorting: false,
            cell: ({ row }) => row.original.comment ?? '–',
        },
    ];
    return (
        <DataTable<Mapping>
            caption={t.caption}
            columns={columns}
            rows={window.rows}
            rowId={(row) => String(row.key)}
            page={window.page}
            sorting={[]}
            onPageChange={listing.onPageChange}
            onSortingChange={() => undefined}
            search={listing.search}
            optionalColumns={['comment']}
            filters={
                mappings.relationships.length > 0 ? (
                    <DataTableFacet
                        title={t.relationship}
                        options={mappings.relationships.map((value) => ({ value, label: word(value) }))}
                        selected={relationship}
                        onChange={(picked) =>
                            listing.filter({ ...filters, relationship: picked.join(',') || undefined })
                        }
                        clearLabel={messages.conceptMaps.clear}
                    />
                ) : undefined
            }
            empty={
                <EmptyState
                    icon={<ListIcon aria-hidden="true" />}
                    title={window.q || relationship.length > 0 ? t.noMappingsMatch : t.noMappings}
                />
            }
        />
    );
}

/** The mappings as a graph: source codes on the left, their targets on the right, laid out by ELK. */
function GraphTab({ map, graph, editable }: Readonly<{ map: ConceptMap; graph: Graph; editable: boolean }>) {
    const messages = useConsoleMessages();
    const t = messages.conceptMap;
    const { conditional } = messages.terms;
    const word = useRelationshipWord();
    const conditioned = useRelationship();
    // The graph is built once per answer and language, so the layout runs once for it.
    const flow = useMemo<FlowGraph>(
        () => ({
            nodes: graph.nodes.map((node) => {
                const kind = node.systemName ?? (node.side === 'source' ? t.graph.source : t.graph.target);
                return {
                    id: node.id,
                    type: 'status',
                    label: `${kind}: ${node.code}${node.display ? ` ${node.display}` : ''}`,
                    data: { kind, title: node.code, ...(node.display ? { line: node.display } : {}) },
                    partition: node.side === 'source' ? 0 : 2,
                };
            }),
            edges: mappingLines(
                graph.edges.map((edge) => ({
                    source: edge.source,
                    target: edge.target,
                    word: relationshipWord(t.relationships, edge.relationship),
                    conditional: edge.dependsOn.length > 0,
                })),
                conditional,
            ).map((line) => ({ ...line, type: 'state' })),
        }),
        [graph, t, conditional],
    );
    const layout = useElkLayout(flow, 'pipeline');
    const [picked, setPicked] = useState<string | null>(null);
    const [q, setQ] = useState(graph.q);
    const node = graph.nodes.find((each) => each.id === picked);
    const linked = node
        ? graph.edges
              .filter((edge) => (node.side === 'source' ? edge.source : edge.target) === node.id)
              .map((edge) => ({
                  edge,
                  other: graph.nodes.find((each) => each.id === (node.side === 'source' ? edge.target : edge.source)),
              }))
        : [];
    const find = (event: FormEvent) => {
        event.preventDefault();
        router.get('/concept-map', { id: map.id, tab: 'graph', ...(q.trim() ? { q: q.trim() } : {}) });
    };
    const sources = [...new Set(map.groups.map((group) => group.sourceName ?? group.source ?? ''))].join(', ');
    const targets = [...new Set(map.groups.map((group) => group.targetName ?? group.target ?? ''))].join(', ');
    return (
        <div className="flex flex-col gap-3">
            <form onSubmit={find} className="flex max-w-md items-center gap-2" role="search">
                <Input
                    aria-label={t.findSource}
                    placeholder={t.findSource}
                    value={q}
                    onChange={(event) => setQ(event.target.value)}
                />
                <Button type="submit" variant="outline">
                    {t.graph.find}
                </Button>
            </form>
            {graph.nodes.length === 0 ? (
                <EmptyState icon={<WorkflowIcon aria-hidden="true" />} title={t.graph.empty} />
            ) : (
                <>
                    <p className="text-sm text-muted-foreground">
                        {t.graph.sides(sources, targets)}
                        {graph.shown < graph.matching ? ` · ${t.graph.shown(graph.shown, graph.matching)}` : null}
                    </p>
                    <FlowView
                        label={t.graph.label(map.name)}
                        mode="read"
                        ready={layout.ready}
                        nodes={layout.nodes}
                        edges={layout.edges}
                        selected={picked}
                        onSelect={setPicked}
                        detail={
                            node ? (
                                <FlowDetailPanel
                                    kind={`${node.side === 'source' ? t.graph.source : t.graph.target} · ${
                                        node.systemName ?? node.system ?? ''
                                    }`}
                                    title={node.display ?? node.code}
                                    id={node.code}
                                >
                                    <div className="flex flex-col gap-3 text-sm">
                                        <span className="font-medium">
                                            {node.side === 'source' ? t.graph.mappedTo : t.graph.mappedFrom}
                                        </span>
                                        {linked.length === 0 ? (
                                            <span className="text-muted-foreground">{t.graph.nothing}</span>
                                        ) : (
                                            <ul className="flex flex-col gap-2">
                                                {linked.map(({ edge, other }) => (
                                                    <li key={edge.id} className="flex flex-col gap-0.5">
                                                        <span>
                                                            {conditioned(word(edge.relationship), edge.dependsOn)} ·{' '}
                                                            <code>{other?.code}</code> {other?.display}
                                                        </span>
                                                        <Rules dependsOn={edge.dependsOn} products={edge.products} />
                                                        {edge.comment ? (
                                                            <span className="text-muted-foreground">
                                                                {edge.comment}
                                                            </span>
                                                        ) : null}
                                                    </li>
                                                ))}
                                            </ul>
                                        )}
                                        <span className="flex flex-wrap gap-2">
                                            {node.system ? (
                                                <Button
                                                    variant="outline"
                                                    size="sm"
                                                    render={<AppLink href={conceptHref(node.system, node.code)} />}
                                                    nativeButton={false}
                                                >
                                                    {t.graph.openConcept}
                                                </Button>
                                            ) : null}
                                            {editable ? (
                                                <Button
                                                    variant="outline"
                                                    size="sm"
                                                    render={<AppLink href={conceptMapEditHref(map.id)} />}
                                                    nativeButton={false}
                                                >
                                                    {t.graph.edit}
                                                </Button>
                                            ) : null}
                                        </span>
                                    </div>
                                </FlowDetailPanel>
                            ) : undefined
                        }
                    />
                </>
            )}
        </div>
    );
}

/** The resource as the server sent it, with Copy and Download. */
function JsonTab({ map }: Readonly<{ map: ConceptMap }>) {
    const t = useConsoleMessages().conceptMap;
    const download = () => {
        const href = URL.createObjectURL(new Blob([map.json], { type: 'application/fhir+json' }));
        const link = document.createElement('a');
        link.href = href;
        link.download = `ConceptMap-${map.id}.json`;
        link.click();
        URL.revokeObjectURL(href);
    };
    return (
        <div className="flex flex-col gap-2">
            <div className="flex justify-end">
                <Button variant="outline" size="sm" onClick={download}>
                    <DownloadIcon aria-hidden="true" />
                    {t.download}
                </Button>
            </div>
            <JsonBlock label={t.tabs.json} text={map.json} />
        </div>
    );
}

/** The facts beside the mappings: where it is published, its scopes and groups. */
function Details({ map }: Readonly<{ map: ConceptMap }>) {
    const t = useConsoleMessages().conceptMap;
    const format = useFormat();
    return (
        <Card className="h-fit">
            <CardHeader>
                <CardTitle>{t.details}</CardTitle>
            </CardHeader>
            <CardContent>
                <DefinitionList
                    items={[
                        {
                            id: 'canonical',
                            label: t.canonical,
                            value: map.url ? <span className="break-all">{map.url}</span> : t.none,
                        },
                        { id: 'sourceScope', label: t.sourceScope, value: map.sourceScope ?? t.none },
                        { id: 'targetScope', label: t.targetScope, value: map.targetScope ?? t.none },
                        { id: 'publisher', label: t.publisher, value: map.publisher ?? t.none },
                        {
                            id: 'groups',
                            label: t.groups,
                            value: (
                                <ul className="flex flex-col gap-1">
                                    {map.groups.map((group, index) => (
                                        <li key={index}>
                                            {t.group(
                                                group.sourceName ?? group.source ?? '–',
                                                group.targetName ?? group.target ?? '–',
                                            )}
                                            {group.unmapped ? (
                                                <span className="block text-xs text-muted-foreground">
                                                    {unmappedLine(group.unmapped, t)}
                                                </span>
                                            ) : null}
                                        </li>
                                    ))}
                                </ul>
                            ),
                        },
                        { id: 'unmapped', label: t.unmapped, value: t.unmappedCount(map.unmapped) },
                        { id: 'updated', label: t.updated, value: map.updated ? format.date(map.updated) : t.none },
                    ]}
                />
            </CardContent>
        </Card>
    );
}

/** The delete of a stored concept map: it asks for the name before it acts. */
function DeleteDialog({
    map,
    open,
    onOpenChange,
}: Readonly<{ map: ConceptMap; open: boolean; onOpenChange: (open: boolean) => void }>) {
    const t = useConsoleMessages().conceptMap;
    const [processing, setProcessing] = useState(false);
    return (
        <ConfirmDialog
            open={open}
            onOpenChange={onOpenChange}
            title={t.deleteTitle(map.name)}
            description={t.deleteLine}
            confirmLabel={t.deleteConfirm}
            destructive
            typeToConfirm={map.name}
            processing={processing}
            onConfirm={() =>
                router.delete('/concept-map', {
                    data: { id: map.id },
                    onStart: () => setProcessing(true),
                    onFinish: () => {
                        setProcessing(false);
                        onOpenChange(false);
                    },
                })
            }
        />
    );
}

/** One concept map: its mappings, its graph and its JSON. */
function ConceptMapView({ props, map }: Readonly<{ props: Props; map: ConceptMap }>) {
    const messages = useConsoleMessages();
    const t = messages.conceptMap;
    const lists = messages.conceptMaps;
    const words = messages.valueSets;
    const page = usePage();
    const errors = page.props.errors as Record<string, string | undefined>;
    const editable = map.source === 'stored' && page.props.reader?.abilities.editConceptMaps === true;
    const [deleting, setDeleting] = useState(false);
    const more: MenuAction[] = [
        ...(map.source === 'stored'
            ? [{ id: 'history', label: lists.history, href: historyHref('ConceptMap', map.id) }]
            : []),
        ...(editable
            ? [{ id: 'delete', label: lists.delete, destructive: true, onSelect: () => setDeleting(true) }]
            : []),
    ];
    const tab = (key: Tab, title: string) => ({
        title,
        href: conceptMapHref(map.id, key === 'mappings' ? {} : { tab: key }),
        isActive: props.tab === key,
    });
    return (
        <>
            <PageHeader
                title={map.name}
                description={
                    <span className="flex flex-wrap items-center gap-x-3 gap-y-1">
                        {map.status ? (
                            <StatusBadge tone={STATUS_TONES[map.status] ?? 'neutral'}>
                                {words.statuses[map.status] ?? map.status}
                            </StatusBadge>
                        ) : null}
                        <span>{t.meta(map.version, map.mappings, map.groups.length)}</span>
                        <StatusBadge tone={SOURCE_TONES[map.source]}>
                            {words.origins[map.source] ?? map.source}
                        </StatusBadge>
                        {map.url ? <CopyButton text={map.url} label={t.copyCanonical} iconOnly /> : null}
                    </span>
                }
                primary={
                    editable ? (
                        <Button render={<AppLink href={conceptMapEditHref(map.id)} />} nativeButton={false}>
                            {lists.edit}
                        </Button>
                    ) : undefined
                }
                secondary={
                    map.url ? (
                        <Button
                            variant="outline"
                            render={<AppLink href={translateHref(map.url, map.translateSystem)} />}
                            nativeButton={false}
                        >
                            <ArrowRightLeftIcon aria-hidden="true" />
                            {t.tryTranslate}
                        </Button>
                    ) : undefined
                }
                more={more.length > 0 ? more : undefined}
            />
            {errors.delete ? (
                <Alert variant="destructive">
                    <TriangleAlertIcon aria-hidden="true" />
                    <AlertTitle>{t.deleteRefused(errors.delete)}</AlertTitle>
                </Alert>
            ) : null}
            {map.description ? <p className="max-w-3xl text-sm text-muted-foreground">{map.description}</p> : null}
            <PageTabs
                label={t.tabs.label}
                tabs={[tab('mappings', t.tabs.mappings), tab('graph', t.tabs.graph), tab('json', t.tabs.json)]}
            />
            {props.tab === 'mappings' && props.mappings ? (
                <div className="grid grid-cols-[minmax(0,1fr)] items-start gap-4 lg:grid-cols-[minmax(0,1fr)_20rem]">
                    <MappingsTable map={map} mappings={props.mappings} relationship={props.relationship} />
                    <Details map={map} />
                </div>
            ) : null}
            {props.tab === 'graph' && props.graph ? (
                <GraphTab map={map} graph={props.graph} editable={editable} />
            ) : null}
            {props.tab === 'json' ? <JsonTab map={map} /> : null}
            {map.source === 'stored' ? null : <p className="text-sm text-muted-foreground">{t.readOnly}</p>}
            {editable ? <DeleteDialog map={map} open={deleting} onOpenChange={setDeleting} /> : null}
        </>
    );
}

/** A concept map's page. */
export default function ConceptMapPage(props: Readonly<Props>) {
    const name = props.conceptMap.state === 'ready' ? props.conceptMap.value.name : props.id;
    return (
        <>
            <Head title={name} />
            {props.conceptMap.state === 'failed' ? (
                <FailureNote failure={props.conceptMap.failure} />
            ) : (
                <ConceptMapView props={props} map={props.conceptMap.value} />
            )}
        </>
    );
}

ConceptMapPage.layout = ({ id, conceptMap }: Props): FrameProps => ({
    crumbs: [
        { nav: 'conceptMaps', href: '/concept-maps' },
        { title: conceptMap.state === 'ready' ? conceptMap.value.name : id, href: conceptMapHref(id) },
    ],
});
