// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { useLocale } from '@ferrohealth/ui';

import { en, type ConsoleMessages } from './en';
import { nl } from './nl';

const catalogs: Record<string, ConsoleMessages> = { en, nl };

/** The languages the console has every word of, each named in itself. */
export const languages = [
    { code: 'en', name: 'English' },
    { code: 'nl', name: 'Nederlands' },
] as const;

/** The console's own words in the page's language. */
export function useConsoleMessages(): ConsoleMessages {
    return catalogs[useLocale()] ?? en;
}

/** A page of the sidebar, by the key of its name in `nav`. */
export type NavKey = keyof ConsoleMessages['nav'];
