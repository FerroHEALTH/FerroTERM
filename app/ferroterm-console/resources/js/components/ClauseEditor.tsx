// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    Button,
    Field,
    FieldLabel,
    Input,
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
} from '@ferrohealth/ui';
import { PlusIcon, TriangleAlertIcon, XIcon } from 'lucide-react';
import { useId } from 'react';

import { useConsoleMessages } from '@/lang';

/** One code a clause names (`view::composer::ConceptForm`). */
export type ConceptForm = { code: string; display: string };

/** One filter of a clause (`view::composer::FilterForm`). */
export type FilterForm = { property: string; op: string; value: string };

/** One clause of the composer (`view::composer::ClauseForm`). */
export type ClauseForm = {
    included: boolean;
    system: string;
    version: string;
    valueSets: string[];
    concepts: ConceptForm[];
    filters: FilterForm[];
};

/** One code system a clause picks from (`view::composer::ComposeSystem`). */
export type ComposeSystem = {
    url: string;
    name: string;
    versions: { code: string; isDefault: boolean; filters: { code: string; operators: string[] }[] }[];
};

/** One published value set a clause can draw in. */
export type Offered = { url: string; name: string };

/** The value a select holds for "none", which a Select item cannot carry as an empty string. */
const NONE = '\u0000';

/** A select over `items`, with "none" as its first item when `none` names it. */
function Picker({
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
function Remove({ label, onClick }: Readonly<{ label: string; onClick: () => void }>) {
    return (
        <Button type="button" variant="ghost" size="icon-sm" aria-label={label} onClick={onClick}>
            <XIcon aria-hidden="true" />
        </Button>
    );
}

/**
 * One include or exclude of the composer: the code system and version it reads, the value sets it
 * draws in, its codes and its filters, and the invariant it breaks, by the number the
 * specification gives it.
 */
export function ClauseEditor({
    clause,
    position,
    systems,
    valueSets,
    broken,
    onChange,
    onRemove,
}: Readonly<{
    clause: ClauseForm;
    position: number;
    systems: ComposeSystem[];
    valueSets: Offered[];
    broken: string | undefined;
    onChange: (clause: ClauseForm) => void;
    onRemove: () => void;
}>) {
    const t = useConsoleMessages().composer;
    const id = useId();
    const system = systems.find((choice) => choice.url === clause.system);
    const edition =
        system?.versions.find((version) => version.code === clause.version) ??
        system?.versions.find((version) => version.isDefault) ??
        system?.versions[0];
    const declared = edition?.filters ?? [];
    const set = (change: Partial<ClauseForm>) => onChange({ ...clause, ...change });
    const setConcept = (at: number, change: Partial<ConceptForm>) =>
        set({
            concepts: clause.concepts.map((concept, index) => (index === at ? { ...concept, ...change } : concept)),
        });
    const setFilter = (at: number, change: Partial<FilterForm>) =>
        set({ filters: clause.filters.map((filter, index) => (index === at ? { ...filter, ...change } : filter)) });
    return (
        <section
            aria-labelledby={`${id}-title`}
            className="flex flex-col gap-3 rounded-lg border p-4 data-[broken=true]:border-destructive/60"
            data-broken={broken ? true : undefined}
        >
            <div className="flex items-center gap-2">
                <h3 id={`${id}-title`} className="text-sm font-semibold">
                    {t.clause(clause.included, position)}
                </h3>
                <span className="text-sm text-muted-foreground">{clause.system ? t.fromSystem : t.fromValueSets}</span>
                <span className="ml-auto">
                    <Remove label={t.removeClause(clause.included, position)} onClick={onRemove} />
                </span>
            </div>
            <div className="grid gap-3 md:grid-cols-2">
                <Field>
                    <FieldLabel htmlFor={`${id}-system`}>{t.system}</FieldLabel>
                    <Picker
                        id={`${id}-system`}
                        value={clause.system}
                        none={t.noSystem}
                        items={systems.map((choice) => ({ value: choice.url, label: choice.name }))}
                        onChange={(value) => set({ system: value, version: '' })}
                    />
                </Field>
                {system ? (
                    <Field>
                        <FieldLabel htmlFor={`${id}-version`}>{t.version}</FieldLabel>
                        <Picker
                            id={`${id}-version`}
                            value={clause.version}
                            none={t.defaultVersion}
                            items={system.versions.map((version) => ({ value: version.code, label: version.code }))}
                            onChange={(value) => set({ version: value })}
                        />
                    </Field>
                ) : null}
            </div>
            {clause.valueSets.length > 0 ? (
                <div className="flex flex-col gap-2">
                    <span className="text-sm font-medium">{t.valueSets}</span>
                    {clause.valueSets.map((canonical, index) => (
                        <div key={index} className="flex items-end gap-2">
                            <Field className="flex-1">
                                <FieldLabel htmlFor={`${id}-vs-${index}`} className="sr-only">
                                    {t.valueSet(index + 1)}
                                </FieldLabel>
                                <Picker
                                    id={`${id}-vs-${index}`}
                                    value={canonical}
                                    items={valueSets.map((offered) => ({ value: offered.url, label: offered.name }))}
                                    onChange={(value) =>
                                        set({
                                            valueSets: clause.valueSets.map((held, at) =>
                                                at === index ? value : held,
                                            ),
                                        })
                                    }
                                />
                            </Field>
                            <Remove
                                label={t.removeValueSet(index + 1)}
                                onClick={() => set({ valueSets: clause.valueSets.filter((_, at) => at !== index) })}
                            />
                        </div>
                    ))}
                </div>
            ) : null}
            {clause.concepts.length > 0 ? (
                <div className="flex flex-col gap-2">
                    <span className="text-sm font-medium">{t.codes}</span>
                    {clause.concepts.map((concept, index) => (
                        <div key={index} className="grid grid-cols-[minmax(0,1fr)_minmax(0,2fr)_auto] items-end gap-2">
                            <Field>
                                <FieldLabel htmlFor={`${id}-code-${index}`} className="sr-only">
                                    {t.code(index + 1)}
                                </FieldLabel>
                                <Input
                                    id={`${id}-code-${index}`}
                                    className="font-mono"
                                    value={concept.code}
                                    onChange={(event) => setConcept(index, { code: event.target.value })}
                                />
                            </Field>
                            <Field>
                                <FieldLabel htmlFor={`${id}-display-${index}`} className="sr-only">
                                    {t.display(index + 1)}
                                </FieldLabel>
                                <Input
                                    id={`${id}-display-${index}`}
                                    placeholder={t.displayHint}
                                    value={concept.display}
                                    disabled={!clause.included}
                                    onChange={(event) => setConcept(index, { display: event.target.value })}
                                />
                            </Field>
                            <Remove
                                label={t.removeCode(concept.code)}
                                onClick={() => set({ concepts: clause.concepts.filter((_, at) => at !== index) })}
                            />
                        </div>
                    ))}
                </div>
            ) : null}
            {clause.filters.length > 0 ? (
                <div className="flex flex-col gap-2">
                    <span className="text-sm font-medium">{t.filters}</span>
                    {clause.filters.map((filter, index) => {
                        const operators =
                            declared.find((declaredFilter) => declaredFilter.code === filter.property)?.operators ?? [];
                        return (
                            <div
                                key={index}
                                className="grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)_minmax(0,2fr)_auto] items-end gap-2"
                            >
                                <Field>
                                    <FieldLabel htmlFor={`${id}-property-${index}`} className="sr-only">
                                        {t.property}
                                    </FieldLabel>
                                    {declared.length > 0 ? (
                                        <Picker
                                            id={`${id}-property-${index}`}
                                            label={t.property}
                                            value={filter.property}
                                            items={declared.map((declaredFilter) => ({
                                                value: declaredFilter.code,
                                                label: declaredFilter.code,
                                            }))}
                                            onChange={(value) => setFilter(index, { property: value, op: '' })}
                                        />
                                    ) : (
                                        <Input
                                            id={`${id}-property-${index}`}
                                            value={filter.property}
                                            onChange={(event) => setFilter(index, { property: event.target.value })}
                                        />
                                    )}
                                </Field>
                                <Field>
                                    <FieldLabel htmlFor={`${id}-op-${index}`} className="sr-only">
                                        {t.operator}
                                    </FieldLabel>
                                    {operators.length > 0 ? (
                                        <Picker
                                            id={`${id}-op-${index}`}
                                            label={t.operator}
                                            value={filter.op}
                                            items={operators.map((op) => ({ value: op, label: op }))}
                                            onChange={(value) => setFilter(index, { op: value })}
                                        />
                                    ) : (
                                        <Input
                                            id={`${id}-op-${index}`}
                                            value={filter.op}
                                            onChange={(event) => setFilter(index, { op: event.target.value })}
                                        />
                                    )}
                                </Field>
                                <Field>
                                    <FieldLabel htmlFor={`${id}-value-${index}`} className="sr-only">
                                        {t.filterValue}
                                    </FieldLabel>
                                    <Input
                                        id={`${id}-value-${index}`}
                                        className="font-mono"
                                        value={filter.value}
                                        onChange={(event) => setFilter(index, { value: event.target.value })}
                                    />
                                </Field>
                                <Remove
                                    label={t.removeFilter}
                                    onClick={() => set({ filters: clause.filters.filter((_, at) => at !== index) })}
                                />
                            </div>
                        );
                    })}
                </div>
            ) : null}
            <div className="flex flex-wrap gap-2">
                <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    onClick={() => set({ concepts: [...clause.concepts, { code: '', display: '' }] })}
                >
                    <PlusIcon aria-hidden="true" />
                    {t.addCode}
                </Button>
                <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    onClick={() =>
                        set({
                            filters: [
                                ...clause.filters,
                                { property: declared[0]?.code ?? '', op: declared[0]?.operators[0] ?? '', value: '' },
                            ],
                        })
                    }
                >
                    <PlusIcon aria-hidden="true" />
                    {t.addFilter}
                </Button>
                <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    onClick={() => set({ valueSets: [...clause.valueSets, valueSets[0]?.url ?? ''] })}
                >
                    <PlusIcon aria-hidden="true" />
                    {t.addValueSet}
                </Button>
            </div>
            {broken ? (
                <p role="alert" className="flex items-start gap-2 text-sm text-destructive">
                    <TriangleAlertIcon className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
                    {t.constraints[broken] ?? broken}
                </p>
            ) : null}
        </section>
    );
}
