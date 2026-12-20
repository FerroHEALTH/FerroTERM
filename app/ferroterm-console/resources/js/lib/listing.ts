// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import type { DataTableSearch, PageSize } from '@ferrohealth/ui';
import { router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import type { Window } from '@/types/view';

/** The query a list page is asked by: the window's own keys and the page's filters. */
type Query = Record<string, string | number | boolean | undefined>;

/** How long the search waits after the last key before it asks the server. */
const SEARCH_DELAY_MS = 300;

/**
 * The data table's callbacks for a list the console windows (`view::listing`): each change asks
 * the page again with the query that names it, keeping the rest. The search box answers at once
 * and asks the server once typing pauses.
 */
export function useListing<T>(path: string, window: Window<T>, filters: Query, placeholder: string) {
    const [typed, setTyped] = useState(window.q);
    const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
    const sort = window.sorting[0];
    const base: Query = {
        q: window.q || undefined,
        size: window.page.size === 25 ? undefined : window.page.size,
        sort: sort?.id,
        desc: sort?.desc || undefined,
        ...filters,
    };
    const visit = (query: Query) => {
        const kept = Object.fromEntries(
            Object.entries({ ...base, ...query }).filter(([, value]) => value !== undefined && value !== ''),
        );
        router.get(path, kept, { preserveState: true, preserveScroll: true, replace: true });
    };
    useEffect(() => () => clearTimeout(timer.current), []);
    const search: DataTableSearch = {
        kind: 'live',
        value: typed,
        placeholder,
        onChange: (value) => {
            setTyped(value);
            clearTimeout(timer.current);
            timer.current = setTimeout(() => visit({ q: value, page: undefined }), SEARCH_DELAY_MS);
        },
    };
    return {
        search,
        onPageChange: ({ index, size }: { index: number; size: PageSize }) =>
            visit({ page: index || undefined, size: size === 25 ? undefined : size }),
        onSortingChange: (sorting: { id: string; desc: boolean }[]) =>
            visit({ sort: sorting[0]?.id, desc: sorting[0]?.desc || undefined, page: undefined }),
        filter: (query: Query) => visit({ ...query, page: undefined }),
    };
}
