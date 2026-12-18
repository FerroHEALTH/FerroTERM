// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { expect, test } from '@playwright/test';

import { capture } from './capture';
import { OPERATOR } from './operator';

test.describe('signed in', () => {
    test.use({ storageState: OPERATOR });

    test('the overview of a signed-in operator', async ({ page }) => {
        await page.goto('/');
        await expect(page.getByRole('heading', { level: 1, name: 'Overview' })).toBeVisible();
        await capture(page, 'overview-signed-in');
    });

    test('the user menu', async ({ page }, info) => {
        test.skip(info.project.name === 'phone', 'the phone draws the account in its menu sheet');
        await page.goto('/');
        await page.getByRole('button', { name: /Alex Example/ }).click();
        await expect(page.getByRole('menuitem', { name: 'Log out' })).toBeVisible();
        await capture(page, 'user-menu', { fullPage: false });
        await page.getByRole('menuitem', { name: 'Language' }).hover();
        await expect(page.getByRole('menuitemradio', { name: /Nederlands/ })).toBeVisible();
        await capture(page, 'user-menu-language', { fullPage: false });
    });

    test('the product switcher', async ({ page }, info) => {
        test.skip(info.project.name === 'phone', 'the phone draws the switcher in its menu sheet');
        await page.goto('/');
        await page
            .getByRole('button', { name: /FerroTERM/ })
            .first()
            .click();
        await expect(page.getByRole('menuitem', { name: /FerroSMART/ })).toBeVisible();
        await capture(page, 'switcher', { fullPage: false });
    });

    test('the phone menu', async ({ page }, info) => {
        test.skip(info.project.name !== 'phone', 'the menu sheet is the phone layout');
        await page.goto('/');
        await page.getByRole('button', { name: 'Open the menu' }).click();
        await expect(page.getByRole('dialog')).toBeVisible();
        await capture(page, 'phone-menu', { fullPage: false });
    });
});

// Its own sign-in, so the session the other screens share stays open.
test('log out ends the session at the provider and lands on Signed out', async ({ page }, info) => {
    test.skip(info.project.name === 'phone', 'one sign-out is enough');
    await page.goto('/login');
    await expect(page.getByRole('heading', { level: 1, name: 'Overview' })).toBeVisible();
    await page.getByRole('button', { name: /Alex Example/ }).click();
    await page.getByRole('menuitem', { name: 'Log out' }).click();
    await expect(page).toHaveURL(/\/signed-out$/);
    const session = await page.request.get('/session');
    expect(session.status()).toBe(401);
});
