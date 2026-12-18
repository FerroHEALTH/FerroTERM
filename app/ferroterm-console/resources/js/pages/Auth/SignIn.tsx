// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { SignInPage } from '@ferrohealth/ui';
import { Head, usePage } from '@inertiajs/react';

import { useConsoleMessages } from '@/lang';
import { useAuthFrame } from '@/lib/auth';

/** Sign in, through FerroSMART; a console with no provider says it reads without one. */
export default function SignIn({ configured }: Readonly<{ configured: boolean }>) {
    const t = useConsoleMessages();
    const { site } = usePage().props;
    return (
        <>
            <Head title={t.product} />
            <SignInPage
                {...useAuthFrame()}
                hint={configured ? t.signInHint : t.signInUnconfigured}
                organisation={site?.organisation ?? ''}
                provider={{ name: t.provider, href: configured ? '/login' : '/' }}
            />
        </>
    );
}
