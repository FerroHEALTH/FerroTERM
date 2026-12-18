// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { HelpPage, StatusBadge, type AboutSection } from '@ferrohealth/ui';
import { Head, usePage } from '@inertiajs/react';
import { BookOpenIcon, FileUpIcon, PlayIcon } from 'lucide-react';

import { useConsoleMessages } from '@/lang';
import { recentRequests } from '@/lib/diagnostic';
import { shortcutGroups } from '@/lib/shortcuts';
import type { Part } from '@/types/view';

/** The book every guide links into. */
const BOOK = 'https://ferroterm.eu/docs/';

/** This build of the console (`about::About`). */
type Build = { commit: string; built: string; notes: string; components: { name: string; version: string }[] };

/** One FHIR root the server mounts (`help::Root`). */
type Root = { version: string; release: string; url: string; software: Part<string | null> };

/** The book, what is new, the diagnostic and About, read from this build and from the server. */
export default function Help({ build, roots }: Readonly<{ build: Build; roots: Root[] }>) {
    const t = useConsoleMessages();
    const h = t.help;
    const { product, site, requestId } = usePage().props;
    const software = (root: Root) => (root.software.state === 'failed' ? null : (root.software.value ?? h.noSoftware));
    const diagnostic = [
        `FerroTERM console ${product.version}${build.commit ? ` (${build.commit.slice(0, 10)})` : ''}`,
        ...roots.map((root) => `${root.version}: ${software(root) ?? h.unreachable}`),
        `Requests: ${recentRequests(requestId ?? null).join(', ')}`,
    ].join('\n');
    const sections: AboutSection[] = [
        {
            id: 'console',
            title: h.console,
            facts: [
                { id: 'version', label: h.version, value: product.version },
                {
                    id: 'commit',
                    label: h.commit,
                    value: build.commit ? <code>{build.commit.slice(0, 10)}</code> : h.unnamed,
                },
                { id: 'built', label: h.built, value: build.built || h.unnamed },
                { id: 'licence', label: h.licence, value: 'Business Source License 1.1' },
                { id: 'organisation', label: h.organisation, value: site.organisation || '–' },
                { id: 'specifications', label: h.specifications, value: h.specificationList },
            ],
        },
        {
            id: 'server',
            title: h.server,
            facts: roots.map((root) => ({
                id: root.version,
                label: `${root.version} (${root.release})`,
                value: (
                    <span className="flex flex-col items-start gap-1">
                        {root.software.state === 'failed' ? (
                            <StatusBadge tone="bad">{h.unreachable}</StatusBadge>
                        ) : (
                            <StatusBadge tone="ok">{software(root) ?? h.noSoftware}</StatusBadge>
                        )}
                        <code className="text-xs font-normal text-muted-foreground">{root.url}</code>
                    </span>
                ),
            })),
        },
        {
            id: 'components',
            title: h.components,
            facts: build.components.map((component) => ({
                id: component.name,
                label: component.name,
                value: <code>{component.version}</code>,
            })),
        },
    ];
    return (
        <>
            <Head title={h.about} />
            <HelpPage
                docsSearchAction={BOOK}
                tasks={[
                    {
                        id: 'import',
                        title: h.tasks.import.title,
                        description: h.tasks.import.description,
                        href: `${BOOK}operate/loading-snomed.html`,
                        icon: <FileUpIcon aria-hidden="true" />,
                    },
                    {
                        id: 'value-set',
                        title: h.tasks.valueSet.title,
                        description: h.tasks.valueSet.description,
                        href: `${BOOK}integrate/ecl-value-sets.html`,
                        icon: <BookOpenIcon aria-hidden="true" />,
                    },
                    {
                        id: 'operations',
                        title: h.tasks.operations.title,
                        description: h.tasks.operations.description,
                        href: `${BOOK}tutorials/first-requests.html`,
                        icon: <PlayIcon aria-hidden="true" />,
                    },
                ]}
                guides={[
                    { id: 'book', title: h.guides.book, href: BOOK },
                    { id: 'sync', title: h.guides.sync, href: `${BOOK}operate/sync.html` },
                    { id: 'deploy', title: h.guides.deploy, href: `${BOOK}operate/install.html` },
                    { id: 'api', title: h.guides.api, href: `${BOOK}integrate/fhir-api.html` },
                ]}
                shortcuts={shortcutGroups(t.shortcuts).flatMap((group) => group.shortcuts)}
                release={{
                    version: product.version,
                    notes: [build.notes || h.noNotes],
                    allHref: `${BOOK}changelog.html`,
                }}
                diagnostic={{
                    text: diagnostic,
                    supportHref: 'https://github.com/FerroHEALTH/FerroTERM/issues/new/choose',
                }}
                about={{ sections, text: diagnostic }}
            />
        </>
    );
}
