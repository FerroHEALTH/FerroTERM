// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { I18nProvider } from '@ferrohealth/ui';
import { usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

/** Gives every page the language the server chose for it. */
export function LocaleLayout({ children }: Readonly<{ children: ReactNode }>) {
    const { locale } = usePage().props;
    return <I18nProvider locale={locale ?? 'en'}>{children}</I18nProvider>;
}
