// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    Alert,
    AlertTitle,
    Badge,
    Button,
    Card,
    CardContent,
    CardDescription,
    CardHeader,
    CardTitle,
    ChoiceField,
    DefinitionList,
    Field,
    FieldDescription,
    FieldGroup,
    FieldLabel,
    Input,
    PageHeader,
    PageTabs,
    SettingSourceBadge,
} from '@ferrohealth/ui';
import { Head, router, usePage } from '@inertiajs/react';
import { TriangleAlertIcon } from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { changed, DRAFT_KEYS, draftOf, fixed, type Origin, type SyncDraft, type SyncSettings } from '@/lib/settings';
import type { FrameProps } from '@/types/global';
import type { Part } from '@/types/view';

/** One value of the console's sign-in (`view::settings::Fact`). */
type Fact = { key: string; value: string; source: Origin };

type Props = {
    tab: 'sync' | 'sign-in';
    sync: Part<SyncSettings> | null;
    signIn: { facts: Fact[]; secret: Origin | null };
};

/** Where a value comes from; FerroUI's badge has no words yet for a `--set` argument or an operator. */
function Source({ origin }: Readonly<{ origin: Origin }>) {
    const t = useConsoleMessages().settings;
    if (origin === 'set') return <Badge variant="outline">{t.set}</Badge>;
    if (origin === 'runtime') return <Badge variant="outline">{t.runtime}</Badge>;
    return <SettingSourceBadge source={origin} />;
}

/** One field of the Synchronisation tab, with its source and why it is fixed. */
function SettingField({
    id,
    label,
    hint,
    origin,
    locked,
    children,
}: Readonly<{ id: string; label: string; hint: string; origin: Origin; locked: boolean; children: ReactNode }>) {
    const t = useConsoleMessages().settings;
    return (
        <Field data-disabled={locked || undefined}>
            <div className="flex items-center justify-between gap-2">
                <FieldLabel htmlFor={id}>{label}</FieldLabel>
                <Source origin={origin} />
            </div>
            {children}
            <FieldDescription>{fixed(origin) ? t.fixed : hint}</FieldDescription>
        </Field>
    );
}

/** The sync service's settings: the values the deployment leaves open can be changed and saved. */
function SyncTab({ settings, canChange }: Readonly<{ settings: SyncSettings; canChange: boolean }>) {
    const t = useConsoleMessages().settings;
    const errors = usePage().props.errors as Record<string, string | undefined>;
    const start = draftOf(settings);
    const [draft, setDraft] = useState<SyncDraft>(start);
    const [saving, setSaving] = useState(false);
    const sent = changed(start, draft);
    const origin = (field: keyof SyncDraft): Origin => settings.sources[DRAFT_KEYS[field]] ?? 'default';
    const locked = (field: keyof SyncDraft) => !canChange || fixed(origin(field));
    const text = (
        field: Exclude<keyof SyncDraft, 'activation'>,
        label: string,
        hint: string,
        inputMode?: 'numeric',
    ) => (
        <SettingField id={field} label={label} hint={hint} origin={origin(field)} locked={locked(field)}>
            <Input
                id={field}
                name={field}
                inputMode={inputMode}
                value={draft[field]}
                disabled={locked(field)}
                aria-invalid={errors.settings ? true : undefined}
                onChange={(event) => setDraft({ ...draft, [field]: event.target.value })}
            />
        </SettingField>
    );
    const choices = [
        { value: 'auto', title: t.auto, description: t.autoLine },
        { value: 'manual', title: t.manual, description: t.manualLine },
    ];
    const save = () =>
        router.put('/settings', sent, {
            preserveScroll: true,
            onStart: () => setSaving(true),
            onFinish: () => setSaving(false),
        });
    const subscriptions = Object.entries(settings.subscriptions);
    return (
        <form
            className="flex max-w-2xl flex-col gap-6"
            onSubmit={(event) => {
                event.preventDefault();
                save();
            }}
        >
            {canChange ? null : (
                <Alert>
                    <AlertTitle>{t.cannotChange}</AlertTitle>
                </Alert>
            )}
            {errors.settings ? (
                <Alert variant="destructive">
                    <TriangleAlertIcon aria-hidden="true" />
                    <AlertTitle>{t.refused(errors.settings)}</AlertTitle>
                </Alert>
            ) : null}
            <section className="flex flex-col gap-3">
                <div className="flex items-center justify-between gap-2">
                    <h2 className="text-base font-semibold">{t.newReleases}</h2>
                    <Source origin={origin('activation')} />
                </div>
                {locked('activation') ? (
                    <p className="text-sm">
                        {settings.activation === 'auto' ? t.auto : t.manual}
                        <span className="text-muted-foreground"> {fixed(origin('activation')) ? t.fixed : ''}</span>
                    </p>
                ) : (
                    <ChoiceField
                        legend={t.newReleases}
                        name="activation"
                        choices={choices}
                        value={draft.activation}
                        onChange={(value) => setDraft({ ...draft, activation: value === 'manual' ? 'manual' : 'auto' })}
                    />
                )}
            </section>
            <section className="flex flex-col gap-4">
                <h2 className="text-base font-semibold">{t.schedule}</h2>
                <FieldGroup className="grid gap-4 sm:grid-cols-2">
                    {text('every', t.every, t.everyHint)}
                    {text('at', t.at, t.atHint)}
                    {text('timezone', t.timezone, t.timezoneHint)}
                    {text('retention', t.retention, t.retentionHint, 'numeric')}
                </FieldGroup>
                <SettingField
                    id="webhook"
                    label={t.webhook}
                    hint={t.webhookHint}
                    origin={origin('webhook')}
                    locked={locked('webhook')}
                >
                    <Input
                        id="webhook"
                        name="webhook"
                        type="url"
                        placeholder={settings.webhook.url ?? undefined}
                        value={draft.webhook}
                        disabled={locked('webhook')}
                        onChange={(event) => setDraft({ ...draft, webhook: event.target.value })}
                    />
                    <p className="text-muted-foreground text-sm">
                        {settings.webhook.url === null ? t.webhookNone : t.webhookSet(settings.webhook.url)}
                    </p>
                </SettingField>
            </section>
            <Card>
                <CardHeader>
                    <CardTitle>{t.subscriptions}</CardTitle>
                    <CardDescription>{t.subscriptionsLine}</CardDescription>
                </CardHeader>
                <CardContent>
                    {subscriptions.length === 0 ? (
                        <p className="text-muted-foreground text-sm">{t.noSubscriptions}</p>
                    ) : null}
                    <DefinitionList
                        items={subscriptions.map(([name, taken]) => ({
                            id: name,
                            label: name,
                            value: (
                                <span className="flex flex-col gap-1">
                                    <span>{taken.systems.length === 0 ? t.everySystem : taken.systems.join(', ')}</span>
                                    <span className="text-muted-foreground">
                                        {taken.categories.length === 0 ? t.noCategories : taken.categories.join(', ')}
                                    </span>
                                </span>
                            ),
                            aside: <Source origin={settings.sources[`subscriptions.${name}.systems`] ?? 'default'} />,
                        }))}
                    />
                </CardContent>
            </Card>
            {canChange ? (
                <div className="flex items-center gap-3">
                    <Button type="submit" disabled={saving || Object.keys(sent).length === 0}>
                        {saving ? t.saving : t.save}
                    </Button>
                    {Object.keys(sent).length === 0 ? (
                        <span className="text-muted-foreground text-sm">{t.unchanged}</span>
                    ) : null}
                </div>
            ) : null}
        </form>
    );
}

/** The console's own sign-in, read from its configuration; no secret is drawn. */
function SignInTab({ signIn }: Readonly<{ signIn: Props['signIn'] }>) {
    const t = useConsoleMessages().settings;
    const labels: Record<string, string> = {
        'oidc.issuer': t.issuer,
        'oidc.client_id': t.client,
        'oidc.scopes': t.scopes,
        'session.idle_timeout': t.idle,
        'session.absolute_timeout': t.absolute,
    };
    if (signIn.facts.length === 0) return <p className="text-muted-foreground">{t.noSignIn}</p>;
    return (
        <Card className="max-w-2xl">
            <CardContent className="flex flex-col gap-4">
                <DefinitionList
                    items={signIn.facts.map((fact) => ({
                        id: fact.key,
                        label: labels[fact.key] ?? fact.key,
                        value:
                            fact.key === 'oidc.scopes' ? (
                                <span className="flex flex-wrap gap-1">
                                    {fact.value
                                        .split(' ')
                                        .filter(Boolean)
                                        .map((scope) => (
                                            <Badge key={scope} variant="secondary" className="font-mono">
                                                {scope}
                                            </Badge>
                                        ))}
                                </span>
                            ) : (
                                <span className={fact.key === 'oidc.issuer' ? 'font-mono' : undefined}>
                                    {fact.value}
                                </span>
                            ),
                        aside: <Source origin={fact.source} />,
                    }))}
                />
                <p className="text-muted-foreground text-sm">
                    {signIn.secret === null ? t.noSecret : signIn.secret === 'file' ? t.secretFile : t.secretSet}
                </p>
            </CardContent>
        </Card>
    );
}

export default function Settings({ tab, sync, signIn }: Readonly<Props>) {
    const t = useConsoleMessages().settings;
    const reader = usePage().props.reader;
    const canChange = reader?.abilities.sync === true;
    return (
        <>
            <Head title={t.title} />
            <PageHeader title={t.title} description={t.description} />
            <PageTabs
                label={t.tabs}
                tabs={[
                    { title: t.sync, href: '/settings?tab=sync', isActive: tab === 'sync' },
                    { title: t.signIn, href: '/settings?tab=sign-in', isActive: tab === 'sign-in' },
                ]}
            />
            {tab === 'sign-in' ? (
                <SignInTab signIn={signIn} />
            ) : sync === null ? null : sync.state === 'failed' ? (
                <FailureNote failure={sync.failure} />
            ) : (
                <SyncTab settings={sync.value} canChange={canChange} />
            )}
        </>
    );
}

Settings.layout = (): FrameProps => ({ crumbs: [{ nav: 'settingsPage' }] });
