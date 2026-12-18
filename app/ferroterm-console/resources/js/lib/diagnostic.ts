// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

/** Where this tab keeps the request ids of its last pages. */
const KEY = 'ferroterm-requests';

/** How many request ids the diagnostic carries. */
const KEPT = 5;

/** The request ids this tab kept, newest first. */
function kept(): string[] {
    try {
        const ids: unknown = JSON.parse(sessionStorage.getItem(KEY) ?? '[]');
        return Array.isArray(ids) ? ids.filter((id): id is string => typeof id === 'string') : [];
    } catch {
        return [];
    }
}

/**
 * The request ids of this tab's last pages, newest first, led by `current`, the page now drawn:
 * a first page load has kept nothing yet.
 */
export function recentRequests(current: string | null): string[] {
    const ids = kept();
    return (current ? [current, ...ids.filter((id) => id !== current)] : ids).slice(0, KEPT);
}

/** Keeps the request id a page was answered under; an id names a request, never what it asked. */
export function rememberRequest(id: string | null) {
    if (!id) return;
    sessionStorage.setItem(KEY, JSON.stringify(recentRequests(id)));
}
