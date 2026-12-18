// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { I18nProvider } from '@ferrohealth/ui';
import { usePage } from '@inertiajs/react';
import { useEffect, type ReactNode } from 'react';

import { rememberRequest } from '@/lib/diagnostic';

/** Gives every page the language the server chose for it, and keeps its request id for Help. */
export function LocaleLayout({ children }: Readonly<{ children: ReactNode }>) {
    const { locale, requestId } = usePage().props;
    useEffect(() => {
        document.documentElement.lang = locale ?? 'en';
    }, [locale]);
    useEffect(() => rememberRequest(requestId ?? null), [requestId]);
    return <I18nProvider locale={locale ?? 'en'}>{children}</I18nProvider>;
}
