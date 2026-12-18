// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import type { GoTo, Shortcut } from '@ferrohealth/ui';

import type { ConsoleMessages } from '@/lang/en';

/** The pages `G` then a letter opens, which the shell answers and its dialog lists under "Go to". */
export function goToKeys(t: ConsoleMessages['shortcuts']): GoTo[] {
    return [
        { key: 'c', href: '/code-systems', label: t.codeSystems },
        { key: 'v', href: '/value-sets', label: t.valueSets },
        { key: 'm', href: '/concept-maps', label: t.conceptMaps },
        { key: 'o', href: '/operations', label: t.operations },
        { key: 'r', href: '/releases', label: t.releases },
    ];
}

/** The shortcuts that hold on every page, beside the shell's go-to keys. */
export function generalShortcuts(t: ConsoleMessages['shortcuts']): Shortcut[] {
    return [
        { label: t.search, keys: ['⌘', 'K'] },
        { label: t.list, keys: ['?'] },
        { label: t.sidebar, keys: ['⌘', 'B'] },
        { label: t.close, keys: ['Esc'] },
    ];
}

/** Every shortcut in one list, as Help and Preferences show them. */
export function everyShortcut(t: ConsoleMessages['shortcuts']): Shortcut[] {
    return [
        ...generalShortcuts(t),
        ...goToKeys(t).map(({ key, label }) => ({ label, keys: ['G', key.toUpperCase()] })),
    ];
}
