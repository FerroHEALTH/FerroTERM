// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    Button,
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    CopyButton,
    DefinitionList,
    EmptyState,
    Input,
    Item,
    ItemActions,
    ItemContent,
    ItemDescription,
    ItemTitle,
    PageHeader,
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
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
} from '@ferrohealth/ui';
import { Head, router, usePage } from '@inertiajs/react';
import { ChevronDownIcon, ChevronRightIcon, DotIcon, NetworkIcon, SearchIcon } from 'lucide-react';
import { useId } from 'react';

import { ConceptStatus, MappingList, NameList, NodeLinks } from '@/components/ConceptSheet';
import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { codeSystemHref, conceptHref, hierarchyHref } from '@/lib/code-systems';
import type { FrameCrumb, FrameProps } from '@/types/global';
import type { ConceptView, Mapping, Part, SystemChoice, TreeRow, Walk } from '@/types/view';

type Shows = { concept: Part<ConceptView>; tree: TreeRow[]; walk: Walk; mappings: Part<Mapping[]> };

type Props = {
    systems: Part<SystemChoice[]>;
    system: string;
    version: string;
    code: string;
    language: string;
    shows: Shows | null;
};

/** The search over one code system, which opens the concept search filtered to it. */
function HierarchySearch({ system }: Readonly<{ system: string }>) {
    const t = useConsoleMessages().concept;
    const id = useId();
    return (
        <form role="search" action="/concepts" method="get" className="flex gap-2" aria-labelledby={id}>
            <span id={id} className="sr-only">
                {t.searchHierarchy}
            </span>
            <input type="hidden" name="system" value={system} />
            <Input type="search" name="q" aria-label={t.searchHierarchy} placeholder={t.searchHierarchy} />
            <Button type="submit" variant="outline" size="icon" aria-label={t.searchHierarchy}>
                <SearchIcon aria-hidden="true" />
            </Button>
        </form>
    );
}

/** The served versions of the system, the default first; picking one reads the concept in it. */
function VersionPicker({ choice, props }: Readonly<{ choice: SystemChoice; props: Props }>) {
    const t = useConsoleMessages().concept;
    if (choice.versions.length < 2) return null;
    const current = props.version || choice.versions.find((version) => version.isDefault)?.code || '';
    const items = choice.versions.map((version) => ({
        value: version.code,
        label: version.isDefault ? t.defaultVersion(version.code) : version.code,
    }));
    return (
        <Select
            items={items}
            value={current}
            onValueChange={(next: string | null) =>
                next &&
                router.get(
                    '/hierarchy',
                    Object.fromEntries(
                        Object.entries({
                            system: props.system,
                            code: props.code,
                            version: next,
                            language: props.language,
                        }).filter(([, value]) => value !== ''),
                    ),
                )
            }
        >
            <SelectTrigger aria-label={t.version} className="w-full">
                <SelectValue />
            </SelectTrigger>
            <SelectContent>
                {items.map((item) => (
                    <SelectItem key={item.value} value={item.value}>
                        {item.label}
                    </SelectItem>
                ))}
            </SelectContent>
        </Select>
    );
}

/** The hierarchy around the concept: its path, its siblings where the server lists them, its children. */
function Tree({
    rows,
    system,
    version,
    walk,
}: Readonly<{ rows: TreeRow[]; system: string; version: string; walk: Walk }>) {
    const t = useConsoleMessages().concept;
    return (
        <nav aria-label={t.hierarchy} className="flex flex-col gap-2">
            <ul className="flex flex-col text-sm">
                {rows.map((row, index) => (
                    <li key={`${row.code}-${index}`} style={{ paddingLeft: `${row.depth * 0.875}rem` }}>
                        <AppLink
                            href={conceptHref(system, row.code, version)}
                            aria-current={row.current ? 'page' : undefined}
                            className={
                                row.current
                                    ? 'flex items-center gap-1 rounded-md bg-muted px-1.5 py-1 font-medium'
                                    : 'flex items-center gap-1 rounded-md px-1.5 py-1 hover:bg-muted'
                            }
                        >
                            {row.open ? (
                                <ChevronDownIcon
                                    className="size-3.5 shrink-0 text-muted-foreground"
                                    aria-hidden="true"
                                />
                            ) : row.current ? (
                                <DotIcon className="size-3.5 shrink-0 text-muted-foreground" aria-hidden="true" />
                            ) : (
                                <ChevronRightIcon
                                    className="size-3.5 shrink-0 text-muted-foreground"
                                    aria-hidden="true"
                                />
                            )}
                            <span className="truncate">{row.display ?? row.code}</span>
                        </AppLink>
                    </li>
                ))}
            </ul>
            <p className="text-xs text-muted-foreground">
                {walk.kind === 'filter' ? t.walkFilter(walk.property) : t.walkProperties}
            </p>
        </nav>
    );
}

/** The concept's properties as `$lookup` answered them. */
function PropertyTable({ concept }: Readonly<{ concept: ConceptView }>) {
    const t = useConsoleMessages().concept;
    if (concept.properties.length === 0) return <p className="text-sm text-muted-foreground">{t.noProperties}</p>;
    return (
        <Table>
            <TableCaption className="sr-only">{t.tabs.properties}</TableCaption>
            <TableHeader>
                <TableRow>
                    <TableHead>{t.property}</TableHead>
                    <TableHead>{t.value}</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                {concept.properties.map((property, index) => (
                    <TableRow key={`${property.code}-${index}`}>
                        <TableCell>
                            <code className="text-xs">{property.code}</code>
                            {property.description ? (
                                <span className="block text-xs text-muted-foreground">{property.description}</span>
                            ) : null}
                        </TableCell>
                        <TableCell className="whitespace-normal break-words">{property.value ?? '–'}</TableCell>
                    </TableRow>
                ))}
            </TableBody>
        </Table>
    );
}

/** One concept: its names, properties, mappings and children beside its place in the hierarchy. */
function ConceptPage({
    concept,
    shows,
    props,
    choice,
}: Readonly<{ concept: ConceptView; shows: Shows; props: Props; choice: SystemChoice | undefined }>) {
    const t = useConsoleMessages().concept;
    const current = shows.tree.find((row) => row.current);
    const path = current ? shows.tree.filter((row) => row.open && !row.current && row.depth < current.depth) : [];
    const facts = [
        {
            id: 'system',
            label: t.codeSystem,
            value: (
                <AppLink href={codeSystemHref(concept.system)} className="underline-offset-4 hover:underline">
                    {concept.systemName}
                </AppLink>
            ),
        },
        concept.systemVersion ? { id: 'version', label: t.version, value: concept.systemVersion } : null,
        { id: 'children', label: t.children, value: String(concept.children.length) },
    ].filter((fact) => fact !== null);
    const canCompose = usePage().props.reader?.abilities.editValueSets === true;
    return (
        <>
            <PageHeader
                title={concept.display ?? concept.code}
                description={
                    <span className="flex flex-wrap items-center gap-2">
                        <code className="text-xs">{concept.code}</code>
                        <ConceptStatus inactive={concept.inactive} />
                    </span>
                }
                secondary={
                    <>
                        <CopyButton text={concept.code} label={t.copyCode} />
                        {canCompose ? (
                            <Button
                                variant="outline"
                                render={
                                    <AppLink
                                        href={`/value-set/new?${new URLSearchParams({ system: concept.system, code: concept.code })}`}
                                    />
                                }
                                nativeButton={false}
                            >
                                {t.addToValueSet}
                            </Button>
                        ) : null}
                    </>
                }
            >
                {path.length > 0 ? (
                    <p className="order-first text-sm text-muted-foreground">
                        {path.map((row) => row.display ?? row.code).join(' › ')}
                    </p>
                ) : null}
            </PageHeader>
            <div className="grid items-start gap-4 lg:grid-cols-[18rem_minmax(0,1fr)]">
                <aside className="hidden flex-col gap-3 lg:flex">
                    <HierarchySearch system={props.system} />
                    {choice ? <VersionPicker choice={choice} props={props} /> : null}
                    <Tree rows={shows.tree} system={props.system} version={props.version} walk={shows.walk} />
                </aside>
                <div className="flex min-w-0 flex-col gap-4">
                    {concept.parents.length > 0 ? (
                        <div className="flex flex-col gap-2 lg:hidden">
                            {concept.parents.map((parent) => (
                                <Item
                                    key={parent.code}
                                    variant="outline"
                                    size="sm"
                                    render={<AppLink href={conceptHref(props.system, parent.code, props.version)} />}
                                >
                                    <ItemContent>
                                        <ItemDescription>{t.parent}</ItemDescription>
                                        <ItemTitle>{parent.display ?? parent.code}</ItemTitle>
                                    </ItemContent>
                                    <ItemActions>
                                        <ChevronRightIcon className="size-4" aria-hidden="true" />
                                    </ItemActions>
                                </Item>
                            ))}
                        </div>
                    ) : null}
                    <Tabs defaultValue="names">
                        <TabsList aria-label={t.tabs.label}>
                            <TabsTrigger value="names">{t.tabs.names}</TabsTrigger>
                            <TabsTrigger value="properties">{t.tabs.properties}</TabsTrigger>
                            <TabsTrigger value="mappings">{t.tabs.mappings}</TabsTrigger>
                            <TabsTrigger value="children">{t.tabs.children}</TabsTrigger>
                        </TabsList>
                        <TabsContent value="names">
                            <Card>
                                <CardContent>
                                    <NameList names={concept.designations} />
                                </CardContent>
                            </Card>
                        </TabsContent>
                        <TabsContent value="properties">
                            <Card>
                                <CardContent>
                                    <PropertyTable concept={concept} />
                                </CardContent>
                            </Card>
                        </TabsContent>
                        <TabsContent value="mappings">
                            <Card>
                                <CardContent>
                                    <MappingList mappings={shows.mappings} />
                                </CardContent>
                            </Card>
                        </TabsContent>
                        <TabsContent value="children">
                            <Card>
                                <CardContent>
                                    {concept.children.length > 0 ? (
                                        <NodeLinks system={props.system} nodes={concept.children} />
                                    ) : (
                                        <p className="text-sm text-muted-foreground">{t.noChildren}</p>
                                    )}
                                </CardContent>
                            </Card>
                        </TabsContent>
                    </Tabs>
                    <Card>
                        <CardHeader>
                            <CardTitle>{t.facts}</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <DefinitionList items={facts} />
                        </CardContent>
                    </Card>
                </div>
            </div>
        </>
    );
}

/** The code systems the hierarchy can open, when none is chosen. */
function SystemList({ systems }: Readonly<{ systems: SystemChoice[] }>) {
    const t = useConsoleMessages().concept;
    return (
        <>
            <PageHeader title={t.hierarchy} description={t.chooseLine} />
            <div className="flex max-w-2xl flex-col gap-2">
                {systems.map((choice) => (
                    <Item key={choice.url} variant="outline" render={<AppLink href={hierarchyHref(choice.url)} />}>
                        <ItemContent>
                            <ItemTitle>{choice.name}</ItemTitle>
                            <ItemDescription>
                                <code className="text-xs">{choice.url}</code>
                            </ItemDescription>
                        </ItemContent>
                        <ItemActions>
                            <ChevronRightIcon className="size-4" aria-hidden="true" />
                        </ItemActions>
                    </Item>
                ))}
            </div>
        </>
    );
}

/** A concept in its hierarchy; with no concept named, the way to one. */
export default function ConceptShow(props: Readonly<Props>) {
    const t = useConsoleMessages().concept;
    if (props.systems.state === 'failed') {
        return (
            <>
                <Head title={t.hierarchy} />
                <PageHeader title={t.hierarchy} />
                <FailureNote failure={props.systems.failure} />
            </>
        );
    }
    const systems = props.systems.value;
    const choice = systems.find((system) => system.url === props.system);
    if (!props.system) {
        return (
            <>
                <Head title={t.hierarchy} />
                <SystemList systems={systems} />
            </>
        );
    }
    if (!props.shows) {
        return (
            <>
                <Head title={choice?.name ?? t.hierarchy} />
                <PageHeader title={choice?.name ?? t.hierarchy} description={t.findLine} />
                <div className="flex max-w-xl flex-col gap-3">
                    <HierarchySearch system={props.system} />
                    {choice ? <VersionPicker choice={choice} props={props} /> : null}
                </div>
                <EmptyState icon={<NetworkIcon aria-hidden="true" />} title={t.find} description={t.findLine} />
            </>
        );
    }
    const concept = props.shows.concept;
    return (
        <>
            <Head title={concept.state === 'ready' ? (concept.value.display ?? concept.value.code) : t.hierarchy} />
            {concept.state === 'failed' ? (
                <>
                    <PageHeader title={props.code} />
                    <FailureNote failure={concept.failure} />
                </>
            ) : (
                <ConceptPage concept={concept.value} shows={props.shows} props={props} choice={choice} />
            )}
        </>
    );
}

ConceptShow.layout = (props: Readonly<Props>): FrameProps => {
    const crumbs: FrameCrumb[] = [{ nav: 'concepts', href: '/concepts' }];
    if (!props.system) return { crumbs: [...crumbs, { nav: 'hierarchy' }] };
    const choice =
        props.systems.state === 'ready' ? props.systems.value.find((system) => system.url === props.system) : undefined;
    const name = choice?.name ?? props.system;
    if (!props.code) return { crumbs: [...crumbs, { title: name }] };
    return {
        crumbs: [...crumbs, { title: name, href: hierarchyHref(props.system) }, { title: props.code }],
    };
};
