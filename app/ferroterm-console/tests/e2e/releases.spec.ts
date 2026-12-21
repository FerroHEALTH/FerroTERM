// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { createHash } from 'node:crypto';

import { expect, test } from '@playwright/test';

import { capture } from './capture';
import { OPERATOR } from './operator';

/** The invented code system the import brings in, one version per project so each import stages its own. */
function imported(version: string): Buffer {
    return Buffer.from(
        JSON.stringify({
            resourceType: 'CodeSystem',
            id: 'e2e-imported',
            url: 'https://ferroterm.eu/fhir/CodeSystem/e2e-imported',
            version,
            name: 'E2eImported',
            title: 'An imported code system',
            status: 'draft',
            content: 'complete',
            concept: [{ code: 'one', display: 'One' }],
        }),
    );
}

test.describe('the releases and the sync runs', () => {
    test.use({ storageState: OPERATOR });

    test('the releases list', async ({ page }) => {
        await page.goto('/releases');
        await expect(page.getByRole('heading', { level: 1, name: 'Releases' })).toBeVisible();
        await expect(page.getByRole('link', { name: /e2e-taxonomy-2026-12/ })).toBeVisible();
        await capture(page, 'releases');
    });

    test('an import from the code systems list stages the file and follows its run', async ({ page }, info) => {
        const file = imported(`e2e-${info.project.name}`);
        await page.goto('/code-systems');
        await page.getByRole('button', { name: 'Import a release' }).click();
        const sheet = page.getByRole('dialog', { name: 'Import a release' });
        await expect(sheet).toBeVisible();
        await sheet.getByRole('radio', { name: /FHIR resource/ }).check();
        await sheet.getByLabel('Release file').setInputFiles({
            name: 'e2e-imported.json',
            mimeType: 'application/json',
            buffer: file,
        });
        await sheet.getByLabel('Expected sha256').fill(createHash('sha256').update(file).digest('hex'));
        await capture(page, 'import-sheet', { fullPage: false });
        await sheet.getByRole('button', { name: 'Start build' }).click();
        await expect(page).toHaveURL(/\/sync-run\?id=/);
        await expect(page.getByRole('heading', { level: 1, name: /^Run of/ })).toBeVisible();
        await expect(page.getByText('Succeeded', { exact: true }).first()).toBeVisible({ timeout: 60_000 });
        await expect(page.getByRole('list', { name: 'Steps of the import' })).toBeVisible();
        await capture(page, 'sync-run');
    });

    test('the sync runs list counts what waits to be activated', async ({ page }) => {
        await page.goto('/sync-runs');
        await expect(page.getByRole('heading', { level: 1, name: 'Sync runs' })).toBeVisible();
        await expect(page.getByText('Waiting to activate').filter({ visible: true })).toBeVisible();
        await capture(page, 'sync-runs');
    });

    test('a release asks before it stops being served', async ({ page }) => {
        await page.goto('/release?name=e2e-taxonomy-2026-12');
        await expect(page.getByRole('heading', { level: 1, name: /2026-12/ })).toBeVisible();
        await expect(page.getByRole('table', { name: 'Files read' })).toBeVisible();
        await capture(page, 'release');
        await page.getByRole('button', { name: 'More actions' }).click();
        await page.getByRole('menuitem', { name: 'Stop serving…' }).click();
        const dialog = page.getByRole('alertdialog');
        await expect(dialog).toBeVisible();
        await capture(page, 'release-stop', { fullPage: false });
        await page.keyboard.press('Escape');
        await expect(dialog).toBeHidden();
    });

    test('the stop of the last release of a code system shows the refusal', async ({ page }) => {
        await page.goto('/release?name=e2e-shapes-2026-09');
        await page.getByRole('button', { name: 'More actions' }).click();
        await page.getByRole('menuitem', { name: 'Stop serving…' }).click();
        await page.getByRole('alertdialog').getByRole('button', { name: 'Stop serving' }).click();
        await expect(page.getByRole('alert').filter({ hasText: 'last release of its code system' })).toBeVisible();
        await capture(page, 'release-stop-refused');
    });
});
