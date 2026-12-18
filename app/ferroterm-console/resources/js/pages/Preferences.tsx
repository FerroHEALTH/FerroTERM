// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { ChoiceField, PreferencesPage, useTheme, type PreferenceValues } from '@ferrohealth/ui';
import { Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { languages, useConsoleMessages } from '@/lang';
import { shortcutGroups } from '@/lib/shortcuts';
import type { Preferences as Chosen } from '@/types/global';

/** The time zone value that stands for the browser's own. */
const BROWSER = 'browser';

type Props = { preferences: Chosen; fhirVersions: Chosen['fhirVersion'][] };

/** The reader's choices, kept in this browser; the theme stays with the browser's own storage. */
export default function Preferences({ preferences, fhirVersions }: Readonly<Props>) {
    const t = useConsoleMessages();
    const { locale } = usePage().props;
    const { theme, setTheme } = useTheme();
    const [fhirVersion, setFhirVersion] = useState(preferences.fhirVersion);
    const [processing, setProcessing] = useState(false);
    const zones = Intl.supportedValuesOf('timeZone');
    const initial: PreferenceValues = {
        theme,
        density: preferences.density,
        language: preferences.language ?? locale,
        dateFormat: preferences.dateFormat,
        timeZone: preferences.timeZone ?? BROWSER,
        singleKeyShortcuts: preferences.singleKeyShortcuts,
    };
    const submit = (values: PreferenceValues) => {
        setTheme(values.theme);
        router.put(
            '/preferences',
            {
                language: values.language,
                density: values.density,
                dateFormat: values.dateFormat,
                timeZone: values.timeZone === BROWSER ? null : values.timeZone,
                singleKeyShortcuts: values.singleKeyShortcuts,
                fhirVersion,
            },
            {
                preserveScroll: true,
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
            },
        );
    };
    return (
        <>
            <Head title={t.preferences.title} />
            <PreferencesPage
                initial={initial}
                onSubmit={submit}
                cancelHref="/"
                languages={languages}
                dateFormats={(['medium', 'iso', 'short'] as const).map((value) => ({
                    value,
                    label: t.preferences.dateFormats[value],
                }))}
                timeZones={[
                    { value: BROWSER, label: t.preferences.browserZone },
                    ...zones.map((zone) => ({ value: zone, label: zone })),
                ]}
                shortcuts={shortcutGroups(t.shortcuts).flatMap((group) => group.shortcuts)}
                processing={processing}
            >
                <ChoiceField
                    legend={t.preferences.fhirVersion}
                    name="fhirVersion"
                    choices={fhirVersions.map((version) => ({ value: version, title: version }))}
                    value={fhirVersion}
                    onChange={(next) => {
                        const chosen = fhirVersions.find((version) => version === next);
                        if (chosen) setFhirVersion(chosen);
                    }}
                />
            </PreferencesPage>
        </>
    );
}
