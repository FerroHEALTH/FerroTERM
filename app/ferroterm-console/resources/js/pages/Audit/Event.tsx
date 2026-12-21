// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import {
    Button,
    Card,
    CardContent,
    CardHeader,
    CardTitle,
    DefinitionList,
    JsonBlock,
    PageHeader,
    StatusBadge,
    useFormat,
    type Definition,
} from '@ferrohealth/ui';
import { Head } from '@inertiajs/react';

import { FailureNote } from '@/components/FailureNote';
import { useConsoleMessages } from '@/lang';
import { OUTCOME_TONES, pretty, recordHref, subjectOf, type AuditRow } from '@/lib/audit';
import type { FrameProps } from '@/types/global';
import type { Part } from '@/types/view';

type Props = { event: Part<AuditRow>; json: string | null; id: string };

/** What the event recorded: what happened, to what, how it ended, who asked and from where. */
function Recorded({ event }: Readonly<{ event: AuditRow }>) {
    const messages = useConsoleMessages();
    const t = messages.auditEvent;
    const words = messages.audit;
    const subject = subjectOf(event, words.run);
    const outcome = words.outcomes[event.outcome] ?? event.outcome;
    const items: Definition[] = [
        {
            id: 'event',
            label: t.event,
            value: t.eventValue(words.kinds[event.kind] ?? event.kind, words.actions[event.action] ?? event.action),
        },
        ...(subject === null
            ? []
            : [
                  {
                      id: 'target',
                      label: event.target.run === null ? t.target : t.run,
                      value: <code className="text-xs">{subject}</code>,
                  },
              ]),
        {
            id: 'outcome',
            label: t.outcome,
            value: (
                <span className="flex flex-wrap items-center gap-2">
                    <StatusBadge tone={OUTCOME_TONES[event.outcome]}>
                        {event.status === null ? outcome : `${outcome} ${event.status}`}
                    </StatusBadge>
                    {event.description ? <span>{event.description}</span> : null}
                </span>
            ),
        },
        { id: 'actor', label: t.actor, value: event.actor.subject ?? words.noCredential },
        ...(event.actor.clientId === null ? [] : [{ id: 'client', label: t.client, value: event.actor.clientId }]),
        { id: 'source', label: t.source, value: words.sources[event.source] ?? event.source },
        { id: 'service', label: t.service, value: words.services[event.service] ?? event.service },
        ...(event.requestId === null
            ? []
            : [{ id: 'request', label: t.request, value: <code className="text-xs">{event.requestId}</code> }]),
    ];
    return (
        <Card>
            <CardContent>
                <DefinitionList items={items} />
            </CardContent>
        </Card>
    );
}

/** Where the event's audit message is. */
function Delivery({ event }: Readonly<{ event: AuditRow }>) {
    const t = useConsoleMessages().auditEvent;
    const format = useFormat();
    const delivery = event.delivery;
    return (
        <Card>
            <CardHeader>
                <CardTitle>{t.delivery}</CardTitle>
            </CardHeader>
            <CardContent>
                <DefinitionList
                    items={[
                        {
                            id: 'repository',
                            label: t.repository,
                            value:
                                delivery.state === 'sent'
                                    ? t.sent(format.moment(delivery.at))
                                    : (t.deliveries[delivery.state] ?? delivery.state),
                        },
                        { id: 'format', label: t.format, value: t.formatValue },
                        { id: 'id', label: t.id, value: <code className="text-xs">{event.id}</code> },
                    ]}
                />
            </CardContent>
        </Card>
    );
}

/** One event of an audit trail, with the document as the service recorded it. */
export default function AuditEvent({ event, json, id }: Readonly<Props>) {
    const messages = useConsoleMessages();
    const t = messages.auditEvent;
    const words = messages.audit;
    const title =
        event.state === 'ready'
            ? t.title(
                  words.kinds[event.value.kind] ?? event.value.kind,
                  words.outcomes[event.value.outcome] ?? event.value.outcome,
              )
            : id;
    return (
        <>
            <Head title={title} />
            <PageHeader
                title={title}
                primary={
                    event.state === 'failed' ? undefined : (
                        <Button
                            variant="outline"
                            render={<a href={recordHref(event.value)} download />}
                            nativeButton={false}
                        >
                            {t.download}
                        </Button>
                    )
                }
            />
            {event.state === 'failed' ? (
                <FailureNote failure={event.failure} />
            ) : (
                <>
                    <div className="grid grid-cols-[minmax(0,1fr)] gap-4 lg:grid-cols-[2fr_1fr]">
                        <Recorded event={event.value} />
                        <Delivery event={event.value} />
                    </div>
                    {json === null ? null : <JsonBlock label={t.document} text={pretty(json)} maxHeight="24rem" />}
                </>
            )}
        </>
    );
}

AuditEvent.layout = ({ event, id }: Props): FrameProps => ({
    crumbs: [{ nav: 'audit', href: '/audit' }, { title: event.state === 'ready' ? event.value.recorded : id }],
});
