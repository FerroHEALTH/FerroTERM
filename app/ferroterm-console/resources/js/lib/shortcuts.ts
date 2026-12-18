// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import type { ShortcutGroup } from '@ferrohealth/ui';
import { router } from '@inertiajs/react';
import { useEffect } from 'react';

import type { ConsoleMessages } from '@/lang/en';

/** The pages `G` then a letter opens, by that letter. */
export const goTo: Readonly<Record<string, string>> = {
    c: '/code-systems',
    v: '/value-sets',
    m: '/concept-maps',
    o: '/operations',
    r: '/releases',
};

/** The shortcuts the console answers, as the dialog and Help list them. */
export function shortcutGroups(t: ConsoleMessages['shortcuts']): ShortcutGroup[] {
    return [
        {
            heading: t.general,
            shortcuts: [
                { label: t.search, keys: ['⌘', 'K'] },
                { label: t.list, keys: ['?'] },
                { label: t.sidebar, keys: ['⌘', 'B'] },
                { label: t.close, keys: ['Esc'] },
            ],
        },
        {
            heading: t.goTo,
            shortcuts: [
                { label: t.codeSystems, keys: ['G', 'C'] },
                { label: t.valueSets, keys: ['G', 'V'] },
                { label: t.conceptMaps, keys: ['G', 'M'] },
                { label: t.operations, keys: ['G', 'O'] },
                { label: t.releases, keys: ['G', 'R'] },
            ],
        },
    ];
}

/** Whether a key press lands in a field the reader is typing in. */
function typing(target: EventTarget | null): boolean {
    return (
        target instanceof HTMLElement &&
        (target.isContentEditable || ['INPUT', 'SELECT', 'TEXTAREA'].includes(target.tagName))
    );
}

/** Opens the page of `G` then a letter, while single-key shortcuts are on and no field has focus. */
export function useGoTo(enabled: boolean) {
    useEffect(() => {
        if (!enabled) return;
        let armed = false;
        const onKey = (event: KeyboardEvent) => {
            if (event.metaKey || event.ctrlKey || event.altKey || typing(event.target)) return;
            const key = event.key.toLowerCase();
            const href = armed ? goTo[key] : undefined;
            armed = !armed && key === 'g';
            if (href) {
                event.preventDefault();
                router.visit(href);
            }
        };
        document.addEventListener('keydown', onKey);
        return () => document.removeEventListener('keydown', onKey);
    }, [enabled]);
}
