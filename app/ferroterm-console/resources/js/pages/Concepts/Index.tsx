// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppLink,
    Button,
    DataTable,
    DataTableFacet,
    EmptyState,
    Input,
    PageHeader,
    StatusBadge,
    SegmentedChoice,
    type DataTableColumn,
    type PageSize,
} from '@ferrohealth/ui';
import { Head, router } from '@inertiajs/react';
import { SearchIcon } from 'lucide-react';
import { useId, useState, type FormEvent } from 'react';

import { ConceptSheet } from '@/components/ConceptSheet';
import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { codeSystemHref } from '@/lib/code-systems';
import type { FrameProps } from '@/types/global';
import type { ConceptSheetView, Failure, FindRow, Matched, Mode, Part, SystemChoice, Window } from '@/types/view';

type Props = {
    systems: Part<SystemChoice[]>;
    results: Part<Window<FindRow>> | null;
    /** The code systems a search by code got no answer from (`concepts::Unasked`). */
    unasked: { name: string; failure: Failure }[];
    /** Whether the names of the code systems could not be read. */
    unnamed: boolean;
    preview: Part<ConceptSheetView> | null;
    q: string;
    mode: Mode;
    system: string[];
    status: string[];
    language: string | null;
};

type Query = Record<string, string | number | undefined>;

const MODES: readonly Mode[] = ['words', 'code', 'ecl'];

/** The query that asks this page again: the search as it stands, changed by `change`. */
function useVisit(props: Readonly<Props>) {
    const page = props.results?.state === 'ready' ? props.results.value.page : undefined;
    const base: Query = {
        q: props.q || undefined,
        mode: props.mode === 'words' ? undefined : props.mode,
        system: props.system.join(',') || undefined,
        status: props.status.join(',') || undefined,
        language: props.language ?? undefined,
        size: page && page.size !== 25 ? page.size : undefined,
        page: page?.index || undefined,
    };
    return (change: Query, keepPage = false) => {
        const query = { ...base, ...(keepPage ? {} : { page: undefined }), ...change };
        const kept = Object.fromEntries(
            Object.entries(query).filter(([, value]) => value !== undefined && value !== ''),
        );
        router.get('/concepts', kept, { preserveState: true, preserveScroll: true, replace: true });
    };
}

/** What a match was found on, in words. */
function matchedOn(matched: Matched | null, t: ReturnType<typeof useConsoleMessages>['concepts']): string {
    if (!matched) return '–';
    if (matched.kind === 'display') return t.onDisplay;
    const usage = matched.usage ?? t.designation;
    return matched.language ? `${usage} (${matched.language})` : usage;
}

/** The search form: the mode, the words and its one hint. */
function SearchForm({ props, visit }: Readonly<{ props: Props; visit: ReturnType<typeof useVisit> }>) {
    const t = useConsoleMessages().concepts;
    const id = useId();
    const [mode, setMode] = useState<Mode>(props.mode);
    const [typed, setTyped] = useState(props.q);
    const submit = (event: FormEvent) => {
        event.preventDefault();
        visit({ q: typed.trim() || undefined, mode: mode === 'words' ? undefined : mode });
    };
    return (
        <form role="search" aria-label={t.label} onSubmit={submit} className="flex flex-col gap-2">
            <div className="flex flex-wrap items-center gap-2">
                <SegmentedChoice
                    label={t.searchBy}
                    name="mode"
                    choices={MODES.map((value) => ({ value, label: t.modes[value] }))}
                    value={mode}
                    onChange={(next) => {
                        const picked = MODES.find((value) => value === next);
                        if (picked) setMode(picked);
                    }}
                />
            </div>
            <div className="flex gap-2">
                <Input
                    type="search"
                    aria-label={t.label}
                    aria-describedby={`${id}-hint`}
                    value={typed}
                    placeholder={t.placeholders[mode]}
                    onChange={(event) => setTyped(event.target.value)}
                    className={mode === 'words' ? 'max-w-xl' : 'max-w-xl font-mono'}
                />
                <Button type="submit">
                    <SearchIcon data-icon="inline-start" aria-hidden="true" />
                    {t.search}
                </Button>
            </div>
            <p id={`${id}-hint`} className="text-sm text-muted-foreground">
                {t.hints[mode]}
            </p>
        </form>
    );
}

/** The concepts found, paged by the server. */
function Results({
    props,
    systems,
    window,
    visit,
}: Readonly<{ props: Props; systems: SystemChoice[]; window: Window<FindRow>; visit: ReturnType<typeof useVisit> }>) {
    const t = useConsoleMessages().concepts;
    const searched = props.system.length > 0 ? props.system.length : systems.length;
    const languages = [...new Set(systems.flatMap((choice) => choice.languages))].sort();
    const columns: DataTableColumn<FindRow>[] = [
        {
            id: 'display',
            header: t.display,
            enableSorting: false,
            cell: ({ row }) => (
                <AppLink
                    href={`/concepts?${new URLSearchParams(
                        Object.entries({
                            q: props.q,
                            mode: props.mode === 'words' ? '' : props.mode,
                            system: props.system.join(','),
                            status: props.status.join(','),
                            language: props.language ?? '',
                            page: window.page.index ? String(window.page.index) : '',
                            preview: `${row.original.system}|${row.original.code}`,
                        }).filter(([, value]) => value !== ''),
                    )}`}
                    className="font-medium underline-offset-4 hover:underline"
                >
                    {row.original.display ?? row.original.code}
                </AppLink>
            ),
        },
        {
            id: 'code',
            meta: { phone: 'under' },
            header: t.code,
            enableSorting: false,
            cell: ({ row }) => <code className="text-xs">{row.original.code}</code>,
        },
        {
            id: 'system',
            meta: { phone: 'hide' },
            header: t.system,
            enableSorting: false,
            cell: ({ row }) => (
                <AppLink href={codeSystemHref(row.original.system)} className="underline-offset-4 hover:underline">
                    {row.original.systemName}
                </AppLink>
            ),
        },
        {
            id: 'matched',
            meta: { phone: 'hide' },
            header: t.matched,
            enableSorting: false,
            cell: ({ row }) => <span className="text-muted-foreground">{matchedOn(row.original.matched, t)}</span>,
        },
        {
            id: 'status',
            meta: { oneLine: true, phone: 'under' },
            header: t.status,
            enableSorting: false,
            cell: ({ row }) =>
                row.original.inactive ? (
                    <StatusBadge tone="neutral">{t.inactive}</StatusBadge>
                ) : (
                    <StatusBadge tone="ok">{t.active}</StatusBadge>
                ),
        },
    ];
    return (
        <div className="flex flex-col gap-2">
            {window.page.total > 0 ? (
                <p className="text-sm text-muted-foreground" aria-live="polite">
                    {t.found(window.page.total, searched)}
                </p>
            ) : null}
            <DataTable<FindRow>
                caption={t.caption}
                columns={columns}
                rows={window.rows}
                rowId={(row) => row.key}
                page={window.page}
                sorting={[]}
                onPageChange={({ index, size }: { index: number; size: PageSize }) =>
                    visit({ page: index || undefined, size: size === 25 ? undefined : size }, true)
                }
                onSortingChange={() => undefined}
                optionalColumns={['matched']}
                hiddenColumns={[]}
                filters={
                    <>
                        <DataTableFacet
                            title={t.system}
                            options={systems.map((choice) => ({ value: choice.url, label: choice.name }))}
                            selected={props.system}
                            onChange={(picked) => visit({ system: picked.join(',') || undefined })}
                            clearLabel={t.clear}
                        />
                        <DataTableFacet
                            title={t.status}
                            options={[{ value: 'active', label: t.activeOnly }]}
                            selected={props.status}
                            onChange={(picked) => visit({ status: picked.join(',') || undefined })}
                            clearLabel={t.clear}
                        />
                        {languages.length > 0 ? (
                            <DataTableFacet
                                title={t.language}
                                options={languages.map((tag) => ({ value: tag, label: tag }))}
                                selected={props.language ? [props.language] : []}
                                onChange={(picked) =>
                                    visit({ language: picked.find((tag) => tag !== props.language) ?? undefined })
                                }
                                clearLabel={t.clear}
                            />
                        ) : null}
                    </>
                }
                empty={<EmptyState icon={<SearchIcon aria-hidden="true" />} title={t.none} description={t.noneLine} />}
            />
        </div>
    );
}

/** The concept search: by words, by code or with an expression constraint. */
export default function Concepts(props: Readonly<Props>) {
    const t = useConsoleMessages().concepts;
    const visit = useVisit(props);
    const systems = props.systems.state === 'ready' ? props.systems.value : [];
    const noExpressions =
        props.mode === 'ecl' &&
        !systems.some(
            (choice) => choice.expressions && (props.system.length === 0 || props.system.includes(choice.url)),
        );
    return (
        <>
            <Head title={t.title} />
            <PageHeader
                title={t.title}
                description={t.description}
                secondary={
                    <Button variant="outline" render={<AppLink href="/hierarchy" />} nativeButton={false}>
                        {t.browse}
                    </Button>
                }
            />
            {props.systems.state === 'failed' ? (
                <FailureNote failure={props.systems.failure} />
            ) : (
                <>
                    <SearchForm props={props} visit={visit} />
                    {props.unnamed ? <p className="text-sm text-muted-foreground">{t.unnamed}</p> : null}
                    {noExpressions ? <p className="text-sm text-muted-foreground">{t.noExpressions}</p> : null}
                    {props.results === null ? (
                        <EmptyState
                            icon={<SearchIcon aria-hidden="true" />}
                            title={t.start}
                            description={t.startLine}
                        />
                    ) : props.results.state === 'failed' ? (
                        <FailureNote failure={props.results.failure} />
                    ) : (
                        <Results props={props} systems={systems} window={props.results.value} visit={visit} />
                    )}
                    {props.unasked.length > 0 ? (
                        <div className="flex flex-col gap-2" role="region" aria-label={t.unasked}>
                            <p className="text-sm">{t.unaskedLine}</p>
                            {props.unasked.map((system) => (
                                <div key={system.name}>
                                    <p className="text-sm font-medium">{system.name}</p>
                                    <FailureNote failure={system.failure} />
                                </div>
                            ))}
                        </div>
                    ) : null}
                </>
            )}
            {props.preview ? (
                <ConceptSheet preview={props.preview} onClose={() => visit({ preview: undefined }, true)} />
            ) : null}
        </>
    );
}

Concepts.layout = (): FrameProps => ({ crumbs: [{ nav: 'concepts' }] });
