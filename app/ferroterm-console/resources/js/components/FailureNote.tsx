// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { ErrorState } from '@ferrohealth/ui';

import { useConsoleMessages } from '@/lang';
import type { Failure } from '@/types/view';

/** A read of the terminology server that failed: what went wrong, the request and the server's own issues. */
export function FailureNote({ failure }: Readonly<{ failure: Failure }>) {
    const t = useConsoleMessages().failure;
    const issues = failure.issues.map((issue) => issue.text ?? issue.code);
    return (
        <ErrorState
            status={failure.status ?? undefined}
            title={t[failure.kind]}
            description={[...issues, `${t.request}: ${failure.url}`].join(' ')}
        />
    );
}
