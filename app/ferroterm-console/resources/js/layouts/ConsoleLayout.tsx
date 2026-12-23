// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    AppShell,
    LinkProvider,
    TableSkeleton,
    useSessionWatch,
    type CommandSection,
    type LinkProps,
    type NavGroup,
    toast,
} from '@ferrohealth/ui';
import { Link, router, usePage } from '@inertiajs/react';
import {
    ColumnsIcon,
    DatabaseIcon,
    FileIcon,
    HistoryIcon,
    LayoutGridIcon,
    NetworkIcon,
    PlayIcon,
    SearchIcon,
    WorkflowIcon,
} from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';

import { languages, useConsoleMessages } from '@/lang';
import { product, siblings } from '@/lib/brand';
import { useSlowVisit } from '@/lib/loading';
import { changeLanguage, isSignedIn, signOut } from '@/lib/session';
import { generalShortcuts, goToKeys } from '@/lib/shortcuts';
import type { FrameCrumb } from '@/types/global';

/** An Inertia visit for every link the shell draws. Prefetch stays off. */
function InertiaLink(props: Readonly<LinkProps>) {
    return <Link {...props} />;
}

/** Whether `href` is the page `url` shows, or a page under it. */
export function within(url: string, href: string): boolean {
    const path = url.split('?')[0] ?? url;
    return href === '/' ? path === '/' : path === href || path.startsWith(`${href}/`);
}

/** The sidebar of the design's NAV: Terminology, Operations, Content and Server. */
function useNav(url: string): NavGroup[] {
    const t = useConsoleMessages().nav;
    const item = (title: string, href: string, icon: ReactNode) => ({ title, href, icon, isActive: within(url, href) });
    const sub = (title: string, href: string) => ({ title, href, isActive: within(url, href) });
    const group = (title: string, icon: ReactNode, items: ReturnType<typeof sub>[]) => ({
        title,
        icon,
        isActive: items.some((entry) => entry.isActive),
        defaultOpen: items.some((entry) => entry.isActive),
        items,
    });
    return [
        {
            label: t.terminology,
            items: [
                item(t.overview, '/', <LayoutGridIcon aria-hidden="true" />),
                item(t.codeSystems, '/code-systems', <DatabaseIcon aria-hidden="true" />),
                group(t.concepts, <SearchIcon aria-hidden="true" />, [
                    sub(t.search, '/concepts'),
                    sub(t.hierarchy, '/hierarchy'),
                ]),
                item(t.valueSets, '/value-sets', <ColumnsIcon aria-hidden="true" />),
                item(t.conceptMaps, '/concept-maps', <WorkflowIcon aria-hidden="true" />),
                item(t.history, '/history', <HistoryIcon aria-hidden="true" />),
            ],
        },
        {
            label: t.operations,
            items: [
                group(t.run, <PlayIcon aria-hidden="true" />, [
                    sub(t.operations, '/operations'),
                    sub(t.translate, '/translate'),
                ]),
            ],
        },
        {
            label: t.content,
            items: [
                group(t.imports, <FileIcon aria-hidden="true" />, [
                    sub(t.releases, '/releases'),
                    sub(t.syncRuns, '/sync-runs'),
                ]),
            ],
        },
        {
            label: t.server,
            items: [
                group(t.monitoring, <NetworkIcon aria-hidden="true" />, [
                    sub(t.serverPage, '/server'),
                    sub(t.usage, '/usage'),
                    sub(t.audit, '/audit'),
                ]),
            ],
        },
    ];
}

/** The ⌘K menu's pages: every sidebar page, by its title. */
function useCommands(nav: readonly NavGroup[]): CommandSection[] {
    return nav.map((group) => ({
        heading: group.label ?? '',
        entries: group.items.flatMap((item) =>
            item.items
                ? item.items.map((entry) => ({ id: entry.href, title: entry.title, href: entry.href, icon: item.icon }))
                : [{ id: item.href, title: item.title, href: item.href, icon: item.icon }],
        ),
    }));
}

/** One record the command menu finds (`http::handlers::operations::Record`). */
type Found = { kind: string; title: string; href: string };

/** How long the menu waits after the last key before it asks the server. */
const RECORDS_DELAY_MS = 250;

/**
 * The records whose name holds what is typed in the command menu, from `GET /records`. A search
 * the server refuses leaves the pages alone in the menu.
 */
function useRecords(): { query: string; setQuery: (query: string) => void; section: CommandSection | null } {
    const t = useConsoleMessages().records;
    const [query, setQuery] = useState('');
    const [found, setFound] = useState<Found[]>([]);
    useEffect(() => {
        const words = query.trim();
        if (words === '') {
            setFound([]);
            return undefined;
        }
        let current = true;
        const timer = setTimeout(() => {
            void fetch(`/records?${new URLSearchParams({ q: words })}`, {
                credentials: 'same-origin',
                headers: { accept: 'application/json' },
            })
                .then(async (answer) => (answer.ok ? ((await answer.json()) as { records: Found[] }).records : []))
                .catch(() => [])
                .then((records) => {
                    if (current) setFound(records);
                });
        }, RECORDS_DELAY_MS);
        return () => {
            current = false;
            clearTimeout(timer);
        };
    }, [query]);
    const section =
        found.length > 0
            ? {
                  heading: t.heading,
                  entries: found.map((record) => ({
                      id: record.href,
                      title: record.title,
                      description: t.kinds[record.kind] ?? record.kind,
                      href: record.href,
                  })),
              }
            : null;
    return { query, setQuery, section };
}

/** The console frame around every page: a visitor reads, a signed-in reader edits. */
export function ConsoleLayout({ crumbs = [], children }: Readonly<{ crumbs?: FrameCrumb[]; children: ReactNode }>) {
    const page = usePage();
    const { reader, session, locale, site, preferences, status } = page.props;
    const t = useConsoleMessages();
    const nav = useNav(page.url);
    const slow = useSlowVisit();
    const records = useRecords();
    const pages = useCommands(nav);
    const singleKey = preferences?.singleKeyShortcuts ?? true;
    useEffect(() => {
        const notice = status ? t.notices[status] : undefined;
        if (notice) toast(notice);
    }, [status, t.notices]);
    useSessionWatch({
        session: session ?? null,
        isSignedIn,
        onEnded: () => window.location.assign('/session-expired'),
    });
    return (
        <LinkProvider link={InertiaLink}>
            <AppShell
                product={product}
                products={siblings(site?.products ?? [])}
                organisation={site?.organisation ?? ''}
                nav={nav}
                links={{
                    settingsHref: '/settings',
                    helpHref: '/help',
                    active: within(page.url, '/settings') ? 'settings' : within(page.url, '/help') ? 'help' : undefined,
                }}
                account={{
                    viewer: reader
                        ? {
                              kind: 'person',
                              user: { name: reader.name ?? t.reader.signedIn, role: t.reader.signedIn },
                              profileHref: site?.profile_url ?? '/preferences',
                              signOut: signOut(),
                          }
                        : { kind: 'visitor', signInHref: '/sign-in' },
                    preferencesHref: '/preferences',
                    languages,
                    language: locale ?? 'en',
                    onLanguageChange: changeLanguage,
                }}
                crumbs={crumbs.map((crumb) => ({
                    href: crumb.href,
                    title: 'nav' in crumb ? t.nav[crumb.nav] : crumb.title,
                }))}
                commands={records.section ? [records.section, ...pages] : pages}
                commandQuery={records.query}
                onCommandQueryChange={records.setQuery}
                shortcuts={[{ heading: t.shortcuts.general, shortcuts: generalShortcuts(t.shortcuts) }]}
                goTo={goToKeys(t.shortcuts)}
                singleKeyShortcuts={singleKey}
                onNavigate={(href) => router.visit(href)}
            >
                {/* The page stays mounted while the next one loads, so a visit that fails keeps its fields. */}
                {slow ? <TableSkeleton /> : null}
                <div className={slow ? 'hidden' : 'contents'}>{children}</div>
            </AppShell>
        </LinkProvider>
    );
}
