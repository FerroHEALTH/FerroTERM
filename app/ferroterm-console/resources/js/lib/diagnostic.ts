// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

/** Where this tab keeps the request ids of its last pages. */
const KEY = 'ferroterm-requests';

/** How many request ids the diagnostic carries. */
const KEPT = 5;

/** The request ids of this tab's last pages, newest first. */
export function recentRequests(): string[] {
    try {
        const kept: unknown = JSON.parse(sessionStorage.getItem(KEY) ?? '[]');
        return Array.isArray(kept) ? kept.filter((id): id is string => typeof id === 'string') : [];
    } catch {
        return [];
    }
}

/** Keeps the request id a page was answered under; an id names a request, never what it asked. */
export function rememberRequest(id: unknown) {
    if (typeof id !== 'string' || id === '') return;
    const kept = [id, ...recentRequests().filter((each) => each !== id)].slice(0, KEPT);
    sessionStorage.setItem(KEY, JSON.stringify(kept));
}
