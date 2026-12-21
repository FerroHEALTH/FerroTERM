// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import type { Tone } from '@ferrohealth/ui';

import type { ConsoleMessages } from '@/lang/en';

/** How a run ended (`fhir::sync::record::RunOutcome`). */
export type RunOutcome = 'ok' | 'failed' | 'running' | 'cancelled' | 'other';

/** What started a run (`fhir::sync::record::Trigger`). */
export type Trigger = 'schedule' | 'manual' | 'run-once' | 'activate' | 'import' | 'stop-serving' | 'other';

/** Where one step of an import stands (`view::sync::StepState`). */
export type StepState = 'done' | 'now' | 'todo' | 'failed' | 'cancelled';

/** One step of an import (`view::sync::StepView`). */
export type StepView = { step: string; state: StepState };

/** A release file the offline build read (`fhir::sync::record::FileRead`). */
export type FileRead = { path: string; rows: number; sha256: string };

/** How far the offline build is (`fhir::sync::record::BuildProgress`). */
export type BuildProgress = {
    stage: 'files' | 'read' | 'index' | 'manifest' | 'done' | 'other';
    percent: number;
};

/** An import (`view::sync::ImportView`). */
export type ImportView = {
    file: string;
    lane: 'rf2' | 'fhir' | 'other';
    when: 'stage' | 'serve' | 'other';
    sha256: string;
    bytes: number;
    steps: StepView[];
    release: string | null;
    canonical: string | null;
    version: string | null;
    files: FileRead[];
    build: BuildProgress | null;
};

/** The badge tone of each run outcome. */
export const OUTCOME_TONES: Record<RunOutcome, Tone> = {
    ok: 'ok',
    failed: 'bad',
    running: 'info',
    cancelled: 'neutral',
    other: 'neutral',
};

/** The address of one run's page; the id rides in the query string. */
export function runHref(id: string): string {
    return `/sync-run?${new URLSearchParams({ id })}`;
}

/** The address of one served release's page; the name rides in the query string. */
export function releaseHref(name: string): string {
    return `/release?${new URLSearchParams({ name })}`;
}

/** The address of a run's build log, a download. */
export function logHref(id: string): string {
    return `/sync-run/log?${new URLSearchParams({ id })}`;
}

/** What the sync service's refusal `said` (a problem kind, a status or `unreachable`) means. */
export function refusalText(t: ConsoleMessages['sync'], said: string): string {
    return t.problems[said] ?? t.refused(said);
}

/** The step a running import has reached, its place counted from 1, and how many steps it takes. */
export function reached(steps: readonly StepView[]): { index: number; count: number; step: StepView | undefined } {
    const at = steps.findIndex((step) => step.state !== 'done');
    const index = at === -1 ? steps.length : at + 1;
    return { index, count: steps.length, step: steps[index - 1] };
}

/** A release date as the build records it (`YYYYMMDD`) in ISO 8601, or as written when it is no such date. */
export function releaseDay(recorded: string): string {
    const parts = /^(\d{4})(\d{2})(\d{2})$/.exec(recorded);
    return parts ? `${parts[1]}-${parts[2]}-${parts[3]}` : recorded;
}
