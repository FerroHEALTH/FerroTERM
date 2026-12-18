// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import '../css/app.css';
import { ThemeProvider } from '@ferrohealth/ui';
import { createInertiaApp, router, type ResolvedComponent } from '@inertiajs/react';

import { ConsoleLayout } from '@/layouts/ConsoleLayout';
import { LocaleLayout } from '@/layouts/LocaleLayout';
import { rememberRequest } from '@/lib/diagnostic';

type PageModule = { default: ResolvedComponent };

const pages = import.meta.glob<PageModule>('./pages/**/*.tsx');

void createInertiaApp({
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
    withApp: (app) => <ThemeProvider>{app}</ThemeProvider>,
});

// The root view sets `lang` on the first page; later visits keep it in step,
// and each page's request id is kept for the diagnostic Help copies.
for (const event of ['success', 'navigate'] as const) {
    router.on(event, ({ detail }) => {
        document.documentElement.lang = String(detail.page.props.locale ?? 'en');
        rememberRequest(detail.page.props.requestId);
    });
}
