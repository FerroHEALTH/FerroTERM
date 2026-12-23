// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import '../css/app.css';
import { withConsolePage } from '@ferrohealth/ui';
import { createInertiaApp, type ResolvedComponent } from '@inertiajs/react';

import { ConsoleLayout } from '@/layouts/ConsoleLayout';
import { LocaleLayout } from '@/layouts/LocaleLayout';

type PageModule = { default: ResolvedComponent };

const pages = import.meta.glob<PageModule>('./pages/**/*.tsx');

void createInertiaApp({
    // Names the page a form leaves, so a refused form goes back to it with several tabs open.
    defaults: {
        visitOptions: (_href, options) => ({ headers: withConsolePage(options.headers, window.location) }),
    },
    serverHead: true,
    progress: { color: 'var(--primary)' },
    resolve: async (name) => {
        const page = pages[`./pages/${name}.tsx`];
        if (!page) {
            throw new Error(`Page not found: ${name}`);
        }
        return (await page()).default;
    },
    // The sign-in pages and the error page stand outside the console frame.
    layout: (name) => (name === 'Error' || name.startsWith('Auth/') ? LocaleLayout : [LocaleLayout, ConsoleLayout]),
});
