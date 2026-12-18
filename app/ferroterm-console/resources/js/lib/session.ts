// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { router } from '@inertiajs/react';

/** The CSRF token the root view wrote, read at the moment of use: it changes at each sign-in. */
function csrfToken(): string {
    return document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content ?? '';
}

/**
 * Signs out with a full-page form post: the answer may send the browser on to the provider's
 * end-session endpoint, which an XHR visit cannot follow.
 */
export function signOut() {
    const form = document.createElement('form');
    form.method = 'POST';
    form.action = '/logout';
    const token = document.createElement('input');
    token.type = 'hidden';
    token.name = '_token';
    token.value = csrfToken();
    form.append(token);
    document.body.append(form);
    form.submit();
}

/** Whether the session still holds, as `GET /session` answers. */
export async function isSignedIn(): Promise<boolean> {
    const answer = await fetch('/session', { credentials: 'same-origin', cache: 'no-store' });
    return answer.ok;
}

/** Keeps the reader's language in the session and redraws the page in it. */
export function changeLanguage(locale: string) {
    router.put('/language', { locale }, { preserveScroll: true });
}
