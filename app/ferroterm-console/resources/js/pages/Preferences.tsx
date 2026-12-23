// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { ChoiceField, PreferencesPage, useTheme, type PreferenceValues } from '@ferrohealth/ui';
import { Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { languages, useConsoleMessages } from '@/lang';
import { fill } from '@/lib/format';
import { everyShortcut } from '@/lib/shortcuts';
import type { FrameProps, Preferences as Chosen } from '@/types/global';

type Props = { preferences: Chosen; fhirVersions: Chosen['fhirVersion'][] };

/** The reader's choices, kept in this browser; the theme stays with the browser's own storage. */
export default function Preferences({ preferences, fhirVersions }: Readonly<Props>) {
    const t = useConsoleMessages();
    const { locale, site } = usePage().props;
    const { theme, setTheme } = useTheme();
    const [fhirVersion, setFhirVersion] = useState(preferences.fhirVersion);
    const [processing, setProcessing] = useState(false);
    const zones = Intl.supportedValuesOf('timeZone');
    const initial: PreferenceValues = {
        theme,
        density: preferences.density,
        language: preferences.language ?? locale,
        dateFormat: preferences.dateFormat,
        timeZone: preferences.timeZone ?? site.time_zone,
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
                timeZone: values.timeZone === site.time_zone ? null : values.timeZone,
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
                kept="browser"
                onSubmit={submit}
                cancelHref="/"
                languages={languages}
                timeZones={[
                    { value: site.time_zone, label: fill(t.preferences.siteZone, { zone: site.time_zone }) },
                    ...zones.filter((zone) => zone !== site.time_zone).map((zone) => ({ value: zone, label: zone })),
                ]}
                shortcuts={everyShortcut(t.shortcuts)}
                processing={processing}
                sections={[
                    {
                        id: 'terminology',
                        legend: t.preferences.terminology,
                        content: (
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
                        ),
                    },
                ]}
            />
        </>
    );
}

Preferences.layout = (): FrameProps => ({ crumbs: [{ nav: 'preferences' }] });
