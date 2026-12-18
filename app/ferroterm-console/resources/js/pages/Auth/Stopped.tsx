// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { AuthHeading, AuthLayout, buttonVariants } from '@ferrohealth/ui';
import { Head } from '@inertiajs/react';
import { CircleAlertIcon } from 'lucide-react';

import { useConsoleMessages } from '@/lang';
import { useAuthFrame } from '@/lib/auth';

/** A sign-in `ferrohealth-session` stopped: why, and whether trying again can help. */
export default function Stopped({ code, retry }: Readonly<{ code: string; retry: boolean }>) {
    const t = useConsoleMessages();
    return (
        <>
            <Head title={t.product} />
            <AuthLayout {...useAuthFrame()}>
                <AuthHeading
                    icon={<CircleAlertIcon aria-hidden="true" />}
                    title={t.stopped.title}
                    line={t.stopped.codes[code] ?? t.stopped.codes.not_completed}
                />
                {retry ? (
                    <a href="/sign-in" className={buttonVariants()}>
                        {t.stopped.retry}
                    </a>
                ) : null}
            </AuthLayout>
        </>
    );
}
