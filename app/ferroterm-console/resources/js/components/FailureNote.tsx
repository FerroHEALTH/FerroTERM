// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { ErrorState } from '@ferrohealth/ui';
import { router } from '@inertiajs/react';

import { useConsoleMessages } from '@/lang';
import type { Failure } from '@/types/view';

/**
 * A read of the terminology server that failed: what went wrong, the request and the server's own
 * issues. A server that did not answer, or answered with a 5xx, may answer the same read later, so
 * the note offers to read the page again.
 */
export function FailureNote({ failure }: Readonly<{ failure: Failure }>) {
    const t = useConsoleMessages().failure;
    const issues = failure.issues.map((issue) => issue.text ?? issue.code);
    const passing = failure.kind === 'unreachable' || (failure.status !== null && failure.status >= 500);
    return (
        <ErrorState
            status={failure.status ?? undefined}
            title={t[failure.kind]}
            description={[...issues, `${t.request}: ${failure.url}`].join(' ')}
            onRetry={passing ? () => router.reload() : undefined}
        />
    );
}
