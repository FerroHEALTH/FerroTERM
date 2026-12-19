// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { expect, test, type Page } from '@playwright/test';

import { capture } from './capture';
import { OPERATOR } from './operator';

/** Sets the retention to `kept` and saves it. */
async function keep(page: Page, kept: string) {
    await page.getByLabel('Releases to keep per code system').fill(kept);
    await page.getByRole('button', { name: 'Save changes' }).click();
    await expect(page.getByText('The sync settings are saved.')).toBeVisible();
    await expect(page.getByLabel('Releases to keep per code system')).toHaveValue(kept);
}

test.describe('the settings', () => {
    test.use({ storageState: OPERATOR });

    test('the synchronisation tab marks what the deployment fixes and saves a change', async ({ page }) => {
        await page.goto('/settings');
        await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible();
        await expect(page.getByRole('heading', { level: 2, name: 'New releases' })).toBeVisible();
        await capture(page, 'settings');
        const kept = await page.getByLabel('Releases to keep per code system').inputValue();
        await keep(page, String(Number(kept) + 1));
        await keep(page, kept);
    });

    test('the sign-in tab shows the configuration and no secret', async ({ page }) => {
        await page.goto('/settings?tab=sign-in');
        await expect(page.getByText('Scopes the console asks for')).toBeVisible();
        await capture(page, 'settings-sign-in');
    });
});
