// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { expect, test, type Page } from '@playwright/test';

import { capture } from './capture';

/** The second console of `console-reader.toml`: an empty server, no sync service, a reader who may change nothing. */
const READER = 'http://127.0.0.1:8010';

/** Signs the reader in at the second console, through its own `/login` round trip. */
async function signIn(page: Page) {
    await page.goto(`${READER}/login`);
    await expect(page.getByRole('heading', { level: 1, name: 'Overview' })).toBeVisible();
}

test('a list with nothing in it', async ({ page }) => {
    await page.goto(`${READER}/concept-maps`);
    await expect(page.getByRole('heading', { level: 1, name: 'Concept maps' })).toBeVisible();
    await expect(page.getByText('This server publishes no concept map.')).toBeVisible();
    await capture(page, 'empty');
});

test('a page the reader may not open', async ({ page }) => {
    await signIn(page);
    const answer = await page.goto(`${READER}/value-set/new`);
    expect(answer?.status()).toBe(403);
    await expect(page.getByRole('heading', { level: 1, name: 'You do not have access to this page' })).toBeVisible();
    await capture(page, 'forbidden');
});

test('a page whose service does not answer', async ({ page }) => {
    await page.goto(`${READER}/releases`);
    await expect(page.getByRole('heading', { level: 1, name: 'Releases' })).toBeVisible();
    await capture(page, 'unavailable');
});

test('a page that takes long to load is drawn as loading', async ({ page }) => {
    await page.goto('/');
    let release = () => {};
    const held = new Promise<void>((resolve) => (release = resolve));
    await page.route('**/operations', async (route) => {
        await held;
        await route.continue();
    });
    await page.getByRole('link', { name: 'Run an operation' }).click();
    await expect(page.locator('output[aria-busy="true"]')).toBeVisible();
    // The held request keeps the network busy, so the page is photographed without waiting for it.
    await page.screenshot({ path: `screens/${test.info().project.name}/loading.png`, animations: 'disabled' });
    release();
    await expect(page.getByRole('heading', { level: 1, name: 'Operations' })).toBeVisible();
    await expect(page.locator('output[aria-busy="true"]')).toHaveCount(0);
});
