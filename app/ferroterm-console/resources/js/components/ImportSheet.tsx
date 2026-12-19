// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    Alert,
    AlertTitle,
    Button,
    ChoiceField,
    Field,
    FieldDescription,
    FieldError,
    FieldLabel,
    Input,
    Sheet,
    SheetContent,
    SheetDescription,
    SheetFooter,
    SheetHeader,
    SheetTitle,
} from '@ferrohealth/ui';
import { useForm } from '@inertiajs/react';
import { TriangleAlertIcon } from 'lucide-react';
import type { FormEvent } from 'react';

import { useConsoleMessages } from '@/lang';
import { refusalText } from '@/lib/sync';

/** The form the sheet posts to `POST /releases` (`http::handlers::releases::ImportInput`). */
type ImportForm = { lane: 'rf2' | 'fhir'; when: 'stage' | 'serve'; sha256: string; file: File | null };

/**
 * The import of a release: the kind of file (the two lanes the sync service builds), the file, the
 * sha256 its publisher gives and what happens once it is built. The file streams to the console's
 * server, which sends it on to the sync service.
 */
export function ImportSheet({
    open,
    onOpenChange,
}: Readonly<{ open: boolean; onOpenChange: (open: boolean) => void }>) {
    const messages = useConsoleMessages();
    const t = messages.importSheet;
    const form = useForm<ImportForm>({ lane: 'rf2', when: 'stage', sha256: '', file: null });
    const errors = form.errors as Partial<Record<keyof ImportForm | 'import', string>>;
    // A validation failure names its own field; any other value is the sync service's refusal.
    const said = (field: keyof ImportForm, value: string | undefined) =>
        value === undefined ? undefined : value === field ? t.invalid[field] : refusalText(messages.sync, value);
    const submit = (event: FormEvent) => {
        event.preventDefault();
        form.post('/releases', { forceFormData: true, preserveScroll: true });
    };
    const fileError = said('file', errors.file);
    const shaError = said('sha256', errors.sha256);
    return (
        <Sheet open={open} onOpenChange={onOpenChange}>
            <SheetContent className="w-full overflow-y-auto data-[side=right]:w-full data-[side=right]:sm:max-w-xl">
                <form onSubmit={submit} className="flex min-h-full flex-col" noValidate>
                    <SheetHeader>
                        <SheetTitle>{t.title}</SheetTitle>
                        <SheetDescription>{t.line}</SheetDescription>
                    </SheetHeader>
                    <div className="flex flex-col gap-6 px-4">
                        {errors.import ? (
                            <Alert variant="destructive">
                                <TriangleAlertIcon aria-hidden="true" />
                                <AlertTitle>{refusalText(messages.sync, errors.import)}</AlertTitle>
                            </Alert>
                        ) : null}
                        <ChoiceField
                            legend={t.lane}
                            name="lane"
                            value={form.data.lane}
                            onChange={(lane) => form.setData('lane', lane === 'fhir' ? 'fhir' : 'rf2')}
                            choices={(['rf2', 'fhir'] as const).map((lane) => ({
                                value: lane,
                                title: t.lanes[lane].title,
                                description: t.lanes[lane].description,
                            }))}
                        />
                        <Field data-invalid={fileError ? true : undefined}>
                            <FieldLabel htmlFor="import-file">{t.file}</FieldLabel>
                            <Input
                                id="import-file"
                                type="file"
                                accept={form.data.lane === 'fhir' ? '.json,application/json' : '.zip,application/zip'}
                                aria-invalid={fileError ? true : undefined}
                                onChange={(event) => form.setData('file', event.target.files?.[0] ?? null)}
                            />
                            <FieldDescription>{t.fileLine}</FieldDescription>
                            {fileError ? <FieldError>{fileError}</FieldError> : null}
                        </Field>
                        <Field data-invalid={shaError ? true : undefined}>
                            <FieldLabel htmlFor="import-sha256">{t.sha256}</FieldLabel>
                            <Input
                                id="import-sha256"
                                value={form.data.sha256}
                                spellCheck={false}
                                autoComplete="off"
                                className="font-mono"
                                aria-invalid={shaError ? true : undefined}
                                onChange={(event) => form.setData('sha256', event.target.value.trim())}
                            />
                            <FieldDescription>{t.sha256Line}</FieldDescription>
                            {shaError ? <FieldError>{shaError}</FieldError> : null}
                        </Field>
                        <ChoiceField
                            legend={t.when}
                            name="when"
                            value={form.data.when}
                            onChange={(when) => form.setData('when', when === 'serve' ? 'serve' : 'stage')}
                            choices={(['stage', 'serve'] as const).map((when) => ({
                                value: when,
                                title: t.whens[when].title,
                                description: t.whens[when].description,
                            }))}
                        />
                    </div>
                    <SheetFooter className="mt-auto flex-row items-center gap-2">
                        <Button type="submit" disabled={form.processing}>
                            {form.progress?.percentage !== undefined && form.processing
                                ? t.uploading(form.progress.percentage)
                                : t.start}
                        </Button>
                        <Button type="button" variant="outline" onClick={() => onOpenChange(false)}>
                            {t.cancel}
                        </Button>
                    </SheetFooter>
                </form>
            </SheetContent>
        </Sheet>
    );
}
