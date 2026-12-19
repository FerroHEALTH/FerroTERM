// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { expect, test, type Page } from '@playwright/test';

import { capture } from './capture';
import { OPERATOR } from './operator';

/** Reloads the served set from the server page, which the audit trail then records. */
async function reload(page: Page) {
    await page.getByRole('button', { name: 'Reload the served set' }).click();
    const dialog = page.getByRole('alertdialog');
    await expect(dialog).toBeVisible();
    await dialog.getByRole('button', { name: 'Reload' }).click();
    await expect(page.getByText('The server reloaded its served set.')).toBeVisible();
}

test.describe('the server, its usage and the audit trail', () => {
    test.use({ storageState: OPERATOR });

    test('the server page lists the roots and reloads the served set', async ({ page }) => {
        await page.goto('/server');
        await expect(page.getByRole('heading', { level: 1, name: 'Server' })).toBeVisible();
        await expect(
            page.getByRole('link', { name: 'Open the CapabilityStatement of /r4', exact: true }),
        ).toBeVisible();
        await capture(page, 'server');
        await reload(page);
    });

    test('the API usage counts the calls and opens a client', async ({ page }) => {
        await page.goto('/usage?hours=24');
        await expect(page.getByRole('heading', { level: 1, name: 'API usage' })).toBeVisible();
        await capture(page, 'usage');
        await page.getByRole('link', { name: 'Anonymous calls' }).first().click();
        await expect(page.getByRole('heading', { level: 1, name: 'Anonymous calls' })).toBeVisible();
        await expect(page.getByRole('table', { name: 'By operation' })).toBeVisible();
        await capture(page, 'usage-client');
    });

    test('the audit trail holds the reload and opens it', async ({ page }) => {
        await page.goto('/server');
        await reload(page);
        await page.goto('/audit');
        await expect(page.getByRole('heading', { level: 1, name: 'Audit trail' })).toBeVisible();
        await capture(page, 'audit');
        await page.goto('/audit?kind=reload');
        await page.getByRole('table', { name: 'Audit events' }).getByRole('link').first().click();
        await expect(page.getByRole('heading', { level: 1, name: /^Reload/ })).toBeVisible();
        await expect(page.getByRole('region', { name: 'The event as recorded' })).toBeVisible();
        await capture(page, 'audit-event');
    });
});
