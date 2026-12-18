// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import type { Crumb, DateFormat, Density, FamilyProduct } from '@ferrohealth/ui';

/** What the reader's token lets a page offer (`auth::Abilities`). */
export type Abilities = {
    editCodeSystems: boolean;
    editValueSets: boolean;
    editConceptMaps: boolean;
    deleteValueSets: boolean;
    sync: boolean;
    admin: boolean;
};

/** A FerroHEALTH product the site runs, for the product switcher (`config::Sibling`). */
export type Sibling = { id: Exclude<FamilyProduct, 'ferroterm'>; url: string };

/** The reader's choices, kept in this browser (`preferences::Preferences`). */
export type Preferences = {
    language: 'en' | 'nl' | null;
    density: Density;
    dateFormat: DateFormat;
    timeZone: string | null;
    singleKeyShortcuts: boolean;
    fhirVersion: 'R4' | 'R4B' | 'R5' | 'R6';
};

/** The props every page shares (`HandleInertiaRequests::share`). Optional: an error page may lack one. */
export type SharedProps = {
    locale: 'en' | 'nl';
    preferences: Preferences;
    product: { name: string; version: string };
    site: { organisation: string; profile_url: string | null; products: Sibling[]; time_zone: string };
    reader: { name: string | null; abilities: Abilities } | null;
    session: { secondsLeft: number } | null;
    status: string | null;
    requestId: string | null;
};

/** What a page tells the console frame: its place in the breadcrumb. */
export type FrameProps = { crumbs: Crumb[] };

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: SharedProps;
        layoutProps: FrameProps;
    }
}
