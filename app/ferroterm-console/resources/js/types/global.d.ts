// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import type { Crumb } from '@ferrohealth/ui';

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
export type Sibling = { id: string; name: string; url: string };

/** The props every page shares (`HandleInertiaRequests::share`). Optional: an error page may lack one. */
export type SharedProps = {
    locale: 'en' | 'nl';
    product: { name: string; version: string };
    site: { organisation: string; profile_url: string | null; products: Sibling[] };
    reader: { name: string | null; abilities: Abilities } | null;
    session: { secondsLeft: number } | null;
    status: string | null;
};

/** What a page tells the console frame: its place in the breadcrumb. */
export type FrameProps = { crumbs: Crumb[] };

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: SharedProps;
        layoutProps: FrameProps;
    }
}
