// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    Badge,
    Button,
    Card,
    CardContent,
    ConfirmDialog,
    CopyButton,
    DataTable,
    DataTableFacet,
    EmptyState,
    Item,
    ItemContent,
    ItemTitle,
    PageHeader,
    PageTabs,
    StatusBadge,
    type DataTableColumn,
    type MenuAction,
} from '@ferrohealth/ui';
import { Head, router, usePage } from '@inertiajs/react';
import { BracesIcon, HistoryIcon, ListIcon, TriangleAlertIcon } from 'lucide-react';
import { useState } from 'react';

import { ConceptSheet } from '@/components/ConceptSheet';
import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { SOURCE_TONES, conceptHref } from '@/lib/code-systems';
import { useListing } from '@/lib/listing';
import { STATUS_TONES, historyHref, valueSetEditHref, valueSetHref } from '@/lib/value-sets';
import type { FrameProps } from '@/types/global';
import type { ConceptSheetView, Part, Source, Window } from '@/types/view';

type Tab = 'definition' | 'expansion' | 'json';

/** One clause of the definition (`view::value_set::ClauseView`). */
type Clause = {
    included: boolean;
    system: string | null;
    systemName: string | null;
    version: string | null;
    valueSets: string[];
    concepts: { code: string; display: string | null }[];
    filters: { property: string; op: string; value: string }[];
};

/** A value set's page (`view::value_set::ValueSetPage`). */
type ValueSet = {
    id: string;
    url: string | null;
    name: string;
    version: string | null;
    status: string | null;
    publisher: string | null;
    description: string | null;
    inactive: boolean | null;
    source: Source;
    versionId: string | null;
    clauses: Clause[];
    json: string;
};

/** One code of the expansion (`view::value_set::ExpansionRow`). */
type Row = {
    key: string;
    system: string;
    systemName: string;
    code: string;
    display: string | null;
    inactive: boolean;
};

/** One page of the expansion (`view::value_set::ExpansionView`). */
type Expansion = { rows: Window<Row>; against: string[]; unclosed: boolean };

type Props = {
    id: string;
    valueSet: Part<ValueSet>;
    tab: Tab;
    active: boolean;
    expansion: Part<Expansion> | null;
    preview: Part<ConceptSheetView> | null;
};

/** One clause, with the sentence that says what it selects. */
function ClauseLine({ clause }: Readonly<{ clause: Clause }>) {
    const t = useConsoleMessages().valueSet;
    const source = clause.system ? t.fromSystem(clause.systemName ?? clause.system, clause.version) : t.fromValueSets;
    const expression = [
        ...clause.filters.map((filter) => `${filter.property} ${filter.op} ${filter.value}`),
        ...clause.concepts.map((concept) => (concept.display ? `${concept.code} |${concept.display}|` : concept.code)),
        ...clause.valueSets,
    ];
    const why = clause.included
        ? [
              ...clause.filters.map((filter) => t.filter(filter.property, filter.op, filter.value)),
              ...(clause.concepts.length > 0 ? [t.listed(clause.concepts.length)] : []),
              ...(clause.valueSets.length > 0 ? [t.drawnIn(clause.valueSets.length)] : []),
              ...(clause.system && clause.filters.length === 0 && clause.concepts.length === 0 ? [t.allCodes] : []),
          ]
        : [t.excluded];
    return (
        <li className="flex flex-col gap-1.5 border-b py-3 last:border-b-0">
            <span className="flex flex-wrap items-center gap-2">
                <Badge variant={clause.included ? 'secondary' : 'outline'}>
                    {clause.included ? t.include : t.exclude}
                </Badge>
                {clause.system ? (
                    <AppLink
                        href={`/code-system?${new URLSearchParams({ url: clause.system })}`}
                        className="text-sm font-medium underline-offset-4 hover:underline"
                    >
                        {source}
                    </AppLink>
                ) : (
                    <span className="text-sm font-medium">{source}</span>
                )}
            </span>
            {expression.length > 0 ? (
                <code className="w-fit max-w-full break-all rounded-md bg-muted px-2 py-1 text-xs">
                    {expression.join(', ')}
                </code>
            ) : null}
            <span className="text-sm text-muted-foreground">{why.join(' ')}</span>
        </li>
    );
}

/** The definition: every clause, includes before excludes. */
function Definition({ valueSet }: Readonly<{ valueSet: ValueSet }>) {
    const t = useConsoleMessages().valueSet;
    if (valueSet.clauses.length === 0) {
        return <EmptyState icon={<ListIcon aria-hidden="true" />} title={t.noDefinition} />;
    }
    return (
        <>
            <ul className="flex flex-col">
                {valueSet.clauses.map((clause, index) => (
                    <ClauseLine key={index} clause={clause} />
                ))}
            </ul>
            {valueSet.inactive ? <p className="pt-2 text-sm text-muted-foreground">{t.inactiveIn}</p> : null}
        </>
    );
}

/** One page of the expansion, searched and paged by the server. */
function ExpansionTable({ id, expansion, active }: Readonly<{ id: string; expansion: Expansion; active: boolean }>) {
    const messages = useConsoleMessages();
    const t = messages.valueSet;
    const window = expansion.rows;
    const filters = { id, tab: 'expansion', active: active ? 'true' : undefined };
    const listing = useListing('/value-set', window, filters, t.searchExpansion);
    const sheetHref = (row: Row) =>
        valueSetHref(id, {
            tab: 'expansion',
            ...(window.q ? { q: window.q } : {}),
            ...(window.page.index ? { page: String(window.page.index) } : {}),
            ...(active ? { active: 'true' } : {}),
            preview: `${row.system}|${row.code}`,
        });
    const columns: DataTableColumn<Row>[] = [
        {
            id: 'code',
            header: t.code,
            enableSorting: false,
            cell: ({ row }) => <code className="text-xs">{row.original.code}</code>,
        },
        {
            id: 'display',
            header: t.display,
            enableSorting: false,
            cell: ({ row }) => (
                <AppLink href={sheetHref(row.original)} className="font-medium underline-offset-4 hover:underline">
                    {row.original.display ?? row.original.code}
                </AppLink>
            ),
        },
        {
            id: 'system',
            header: t.system,
            enableSorting: false,
            cell: ({ row }) => row.original.systemName,
        },
        {
            id: 'inactive',
            header: t.inactive,
            enableSorting: false,
            cell: ({ row }) => (row.original.inactive ? t.yes : t.no),
        },
    ];
    return (
        <div className="flex flex-col gap-3">
            {expansion.against.length > 0 ? (
                <p className="text-sm text-muted-foreground">{t.against(expansion.against.join(', '))}</p>
            ) : null}
            {expansion.unclosed ? <p className="text-sm text-muted-foreground">{t.unclosed}</p> : null}
            <DataTable<Row>
                caption={t.caption}
                columns={columns}
                rows={window.rows}
                rowId={(row) => row.key}
                page={window.page}
                sorting={[]}
                onPageChange={listing.onPageChange}
                onSortingChange={() => undefined}
                search={listing.search}
                optionalColumns={['inactive']}
                filters={
                    <DataTableFacet
                        title={t.inactive}
                        options={[{ value: 'true', label: t.activeOnly }]}
                        selected={active ? ['true'] : []}
                        onChange={(picked) =>
                            listing.filter({ ...filters, active: picked.length > 0 ? 'true' : undefined })
                        }
                        clearLabel={messages.valueSets.clear}
                    />
                }
                rowActions={(row) => [
                    { id: 'hierarchy', label: messages.concept.open, href: conceptHref(row.system, row.code) },
                ]}
                empty={
                    <EmptyState icon={<ListIcon aria-hidden="true" />} title={window.q ? t.noCodesMatch : t.noCodes} />
                }
            />
        </div>
    );
}

/** The delete of a stored value set: it asks for the name before it acts. */
function DeleteDialog({
    valueSet,
    open,
    onOpenChange,
}: Readonly<{ valueSet: ValueSet; open: boolean; onOpenChange: (open: boolean) => void }>) {
    const t = useConsoleMessages().valueSet;
    const [processing, setProcessing] = useState(false);
    return (
        <ConfirmDialog
            open={open}
            onOpenChange={onOpenChange}
            title={t.deleteTitle(valueSet.name)}
            description={t.deleteLine}
            confirmLabel={t.deleteConfirm}
            destructive
            typeToConfirm={valueSet.name}
            processing={processing}
            onConfirm={() =>
                router.delete('/value-set', {
                    data: { id: valueSet.id },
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

/** One value set: its definition, its expansion and its JSON. */
function ValueSetView({ props, valueSet }: Readonly<{ props: Props; valueSet: ValueSet }>) {
    const t = useConsoleMessages().valueSet;
    const lists = useConsoleMessages().valueSets;
    const page = usePage();
    const errors = page.props.errors as Record<string, string | undefined>;
    const editable = valueSet.source === 'stored' && page.props.reader?.abilities.editValueSets === true;
    const [deleting, setDeleting] = useState(false);
    const more: MenuAction[] = editable
        ? [{ id: 'delete', label: lists.delete, destructive: true, onSelect: () => setDeleting(true) }]
        : [];
    const tab = (key: Tab, title: string) => ({
        title,
        href: valueSetHref(valueSet.id, key === 'definition' ? {} : { tab: key }),
        isActive: props.tab === key,
    });
    return (
        <>
            <PageHeader
                title={valueSet.name}
                description={
                    <span className="flex flex-wrap items-center gap-x-3 gap-y-1">
                        {valueSet.status ? (
                            <StatusBadge tone={STATUS_TONES[valueSet.status] ?? 'neutral'}>
                                {lists.statuses[valueSet.status] ?? valueSet.status}
                            </StatusBadge>
                        ) : null}
                        <span>{t.meta(valueSet.version)}</span>
                        <StatusBadge tone={SOURCE_TONES[valueSet.source]}>
                            {lists.origins[valueSet.source] ?? valueSet.source}
                        </StatusBadge>
                        {valueSet.url ? (
                            <span className="flex items-center gap-1">
                                <code className="text-xs">{valueSet.url}</code>
                                <CopyButton text={valueSet.url} label={t.copyCanonical} iconOnly />
                            </span>
                        ) : null}
                    </span>
                }
                primary={
                    editable ? (
                        <Button render={<AppLink href={valueSetEditHref(valueSet.id)} />} nativeButton={false}>
                            {lists.edit}
                        </Button>
                    ) : undefined
                }
                secondary={
                    valueSet.source === 'stored' ? (
                        <Button
                            variant="outline"
                            render={<AppLink href={historyHref('ValueSet', valueSet.id)} />}
                            nativeButton={false}
                        >
                            <HistoryIcon aria-hidden="true" />
                            {lists.history}
                        </Button>
                    ) : undefined
                }
                more={more.length > 0 ? more : undefined}
            />
            {errors.delete ? (
                <Item role="alert" variant="outline" className="border-destructive/50 bg-destructive/5">
                    <TriangleAlertIcon className="size-5 text-destructive" aria-hidden="true" />
                    <ItemContent>
                        <ItemTitle>{t.deleteRefused(errors.delete)}</ItemTitle>
                    </ItemContent>
                </Item>
            ) : null}
            {valueSet.description ? (
                <p className="max-w-3xl text-sm text-muted-foreground">{valueSet.description}</p>
            ) : null}
            <PageTabs
                label={t.tabs.label}
                tabs={[
                    tab('definition', t.tabs.definition),
                    tab('expansion', t.tabs.expansion),
                    tab('json', t.tabs.json),
                ]}
            />
            {props.tab === 'definition' ? (
                <Card>
                    <CardContent>
                        <Definition valueSet={valueSet} />
                    </CardContent>
                </Card>
            ) : null}
            {props.tab === 'expansion' ? (
                props.expansion === null ? (
                    <EmptyState icon={<ListIcon aria-hidden="true" />} title={t.noCanonical} />
                ) : props.expansion.state === 'failed' ? (
                    <FailureNote failure={props.expansion.failure} />
                ) : (
                    <ExpansionTable id={valueSet.id} expansion={props.expansion.value} active={props.active} />
                )
            ) : null}
            {props.tab === 'json' ? (
                <Card>
                    <CardContent>
                        {valueSet.json ? (
                            <pre
                                tabIndex={0}
                                aria-label={t.tabs.json}
                                className="max-h-[36rem] overflow-auto rounded-md bg-muted p-3 text-xs"
                            >
                                {valueSet.json}
                            </pre>
                        ) : (
                            <EmptyState icon={<BracesIcon aria-hidden="true" />} title={t.noDefinition} />
                        )}
                    </CardContent>
                </Card>
            ) : null}
            {valueSet.source === 'stored' ? null : <p className="text-sm text-muted-foreground">{t.readOnly}</p>}
            {editable ? <DeleteDialog valueSet={valueSet} open={deleting} onOpenChange={setDeleting} /> : null}
            {props.preview ? (
                <ConceptSheet
                    preview={props.preview}
                    onClose={() =>
                        router.get(
                            '/value-set',
                            Object.fromEntries(
                                Object.entries({
                                    id: valueSet.id,
                                    tab: 'expansion',
                                    q: props.expansion?.state === 'ready' ? props.expansion.value.rows.q : '',
                                    active: props.active ? 'true' : '',
                                }).filter(([, value]) => value !== ''),
                            ),
                            { preserveState: true, preserveScroll: true, replace: true },
                        )
                    }
                />
            ) : null}
        </>
    );
}

/** A value set's page. */
export default function ValueSetPage(props: Readonly<Props>) {
    const name = props.valueSet.state === 'ready' ? props.valueSet.value.name : props.id;
    return (
        <>
            <Head title={name} />
            {props.valueSet.state === 'failed' ? (
                <FailureNote failure={props.valueSet.failure} />
            ) : (
                <ValueSetView props={props} valueSet={props.valueSet.value} />
            )}
        </>
    );
}

ValueSetPage.layout = ({ id, valueSet }: Props): FrameProps => ({
    crumbs: [
        { nav: 'valueSets', href: '/value-sets' },
        { title: valueSet.state === 'ready' ? valueSet.value.name : id, href: valueSetHref(id) },
    ],
});
