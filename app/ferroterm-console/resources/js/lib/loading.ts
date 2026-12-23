// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { router } from '@inertiajs/react';
import { useEffect, useState } from 'react';

/** How long the page an operator leaves stays drawn while the next one loads, in milliseconds. */
const PATIENCE = 500;

/** Whether `visit` leads to another page than the one at `pathname`, so what it draws is not here yet. */
export function leaves(
    visit: { url: URL; method: string; prefetch?: boolean; only: readonly string[] },
    pathname: string,
): boolean {
    return visit.method === 'get' && !visit.prefetch && visit.only.length === 0 && visit.url.pathname !== pathname;
}

/** Whether another page has been loading for longer than an operator should see the old one. */
export function useSlowVisit(): boolean {
    const [slow, setSlow] = useState(false);
    useEffect(() => {
        let timer: number | undefined;
        const stop = () => {
            window.clearTimeout(timer);
            setSlow(false);
        };
        const offStart = router.on('start', ({ detail: { visit } }) => {
            if (!leaves(visit, window.location.pathname)) return;
            window.clearTimeout(timer);
            timer = window.setTimeout(() => setSlow(true), PATIENCE);
        });
        const offFinish = router.on('finish', stop);
        return () => {
            offStart();
            offFinish();
            window.clearTimeout(timer);
        };
    }, []);
    return slow;
}
