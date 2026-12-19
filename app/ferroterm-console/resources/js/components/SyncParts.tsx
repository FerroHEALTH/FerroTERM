// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    Alert,
    AlertTitle,
    Button,
    ConfirmDialog,
    Item,
    ItemActions,
    ItemContent,
    ItemGroup,
    ItemMedia,
    ItemTitle,
    StatusBadge,
} from '@ferrohealth/ui';
import { router, usePage } from '@inertiajs/react';
import { CheckIcon, CircleDashedIcon, LoaderCircleIcon, TriangleAlertIcon, XIcon } from 'lucide-react';
import { useState } from 'react';

import { useConsoleMessages } from '@/lang';
import { STEP_TONES, refusalText, type StepState, type StepView } from '@/lib/sync';

/** The mark of a step in each state. */
function StepMark({ state }: Readonly<{ state: StepState }>) {
    if (state === 'done') return <CheckIcon aria-hidden="true" />;
    if (state === 'now') return <LoaderCircleIcon aria-hidden="true" className="motion-safe:animate-spin" />;
    if (state === 'failed') return <XIcon aria-hidden="true" />;
    return <CircleDashedIcon aria-hidden="true" />;
}

/** The steps of an import in order, each with where it stands. */
export function ImportSteps({ steps }: Readonly<{ steps: readonly StepView[] }>) {
    const t = useConsoleMessages().sync;
    return (
        <ItemGroup role="list" aria-label={t.stepsLabel} className="gap-1">
            {steps.map((step, index) => (
                <Item key={step.step} role="listitem" size="sm" variant={step.state === 'now' ? 'outline' : 'default'}>
                    <ItemMedia variant="icon">
                        <StepMark state={step.state} />
                    </ItemMedia>
                    <ItemContent>
                        <ItemTitle>
                            <span className="text-muted-foreground tabular-nums">{index + 1}.</span>
                            {t.steps[step.step] ?? t.steps.other}
                        </ItemTitle>
                    </ItemContent>
                    <ItemActions>
                        <StatusBadge tone={STEP_TONES[step.state]}>
                            {t.stepStates[step.state] ?? step.state}
                        </StatusBadge>
                    </ItemActions>
                </Item>
            ))}
        </ItemGroup>
    );
}

/** The cancel of a running import, after a confirmation. */
export function CancelBuild({
    id,
    variant = 'outline',
}: Readonly<{ id: string; variant?: 'outline' | 'destructive' }>) {
    const t = useConsoleMessages().syncRun;
    const [open, setOpen] = useState(false);
    const [processing, setProcessing] = useState(false);
    return (
        <>
            <Button type="button" variant={variant} onClick={() => setOpen(true)}>
                {t.cancel}
            </Button>
            <ConfirmDialog
                open={open}
                onOpenChange={setOpen}
                title={t.cancelTitle}
                description={t.cancelLine}
                confirmLabel={t.cancelConfirm}
                destructive
                processing={processing}
                onConfirm={() =>
                    router.post(
                        '/sync-run/cancel',
                        { id },
                        {
                            onStart: () => setProcessing(true),
                            onFinish: () => {
                                setProcessing(false);
                                setOpen(false);
                            },
                        },
                    )
                }
            />
        </>
    );
}

/** The activation of what is staged, after a confirmation that says how many items reach the server. */
export function ActivateStaged({
    staged,
    variant = 'default',
}: Readonly<{ staged: number; variant?: 'default' | 'outline' }>) {
    const t = useConsoleMessages().sync;
    const [open, setOpen] = useState(false);
    const [processing, setProcessing] = useState(false);
    return (
        <>
            <Button type="button" variant={variant} onClick={() => setOpen(true)}>
                {t.activate}
            </Button>
            <ConfirmDialog
                open={open}
                onOpenChange={setOpen}
                title={t.activateTitle}
                description={t.activateLine(staged)}
                confirmLabel={t.activateConfirm}
                processing={processing}
                onConfirm={() =>
                    router.post(
                        '/activation',
                        {},
                        {
                            onStart: () => setProcessing(true),
                            onFinish: () => {
                                setProcessing(false);
                                setOpen(false);
                            },
                        },
                    )
                }
            />
        </>
    );
}

/** The refusals a write of the sync service came back with, one alert each, in the order of `fields`. */
export function SyncRefusals({ fields }: Readonly<{ fields: readonly string[] }>) {
    const sync = useConsoleMessages().sync;
    const errors = usePage().props.errors as Record<string, string | undefined>;
    const refused = fields.flatMap((field) => {
        const said = errors[field];
        return said ? [{ field, said }] : [];
    });
    return refused.map(({ field, said }) => (
        <Alert key={field} variant="destructive">
            <TriangleAlertIcon aria-hidden="true" />
            <AlertTitle>{refusalText(sync, said)}</AlertTitle>
        </Alert>
    ));
}
