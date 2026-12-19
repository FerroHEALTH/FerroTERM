// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { Button, Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@ferrohealth/ui';
import { XIcon } from 'lucide-react';

/** The value a select holds for "none", which a Select item cannot carry as an empty string. */
const NONE = '\u0000';

/** A select over `items`, with "none" as its first item when `none` names it. */
export function Picker({
    id,
    value,
    items,
    none,
    label,
    onChange,
}: Readonly<{
    id?: string;
    value: string;
    items: { value: string; label: string }[];
    none?: string;
    label?: string;
    onChange: (value: string) => void;
}>) {
    const all = none === undefined ? items : [{ value: NONE, label: none }, ...items];
    const known = all.some((item) => item.value === (value || NONE));
    const shown = known ? all : [...all, { value, label: value }];
    return (
        <Select
            items={shown}
            value={value || NONE}
            onValueChange={(next: string | null) => next !== null && onChange(next === NONE ? '' : next)}
        >
            <SelectTrigger id={id} aria-label={label} className="w-full">
                <SelectValue />
            </SelectTrigger>
            <SelectContent>
                {shown.map((item) => (
                    <SelectItem key={item.value} value={item.value}>
                        {item.label}
                    </SelectItem>
                ))}
            </SelectContent>
        </Select>
    );
}

/** A small button that removes one row, named for a screen reader. */
export function Remove({ label, onClick }: Readonly<{ label: string; onClick: () => void }>) {
    return (
        <Button type="button" variant="ghost" size="icon-sm" aria-label={label} onClick={onClick}>
            <XIcon aria-hidden="true" />
        </Button>
    );
}
