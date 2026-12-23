// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { expect, test } from '@playwright/test';

import { capture } from './capture';

test('the overview reads the server', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByRole('heading', { level: 1, name: 'Overview' })).toBeVisible();
    for (const part of ['Needs attention', 'Requests by operation', 'Services', 'Recent changes']) {
        await expect(page.getByText(part, { exact: true }).first()).toBeVisible();
    }
    await capture(page, 'overview');
});

test('the sign-in page', async ({ page }) => {
    await page.goto('/sign-in');
    await capture(page, 'sign-in');
});

test('the preferences page', async ({ page }) => {
    await page.goto('/preferences');
    await expect(page.getByRole('heading', { level: 1, name: 'Preferences' })).toBeVisible();
    await capture(page, 'preferences');
});

test('the help page states the build and the server', async ({ page }) => {
    await page.goto('/help');
    await expect(page.getByText('laravel-rust', { exact: true })).toBeVisible();
    await expect(page.getByText('The changelog has no summary of this release yet.')).toHaveCount(0);
    await capture(page, 'help');
});

test('the keyboard shortcuts dialog', async ({ page }) => {
    await page.goto('/');
    // The shell listens once the page has drawn.
    await expect(page.getByRole('heading', { level: 1, name: 'Overview' })).toBeVisible();
    await page.keyboard.press('?');
    await expect(page.getByRole('dialog')).toBeVisible();
    await capture(page, 'shortcuts', { fullPage: false });
});

test('the command menu', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByRole('heading', { level: 1, name: 'Overview' })).toBeVisible();
    await page.keyboard.press('ControlOrMeta+k');
    await expect(page.getByRole('dialog')).toBeVisible();
    await capture(page, 'command-menu', { fullPage: false });
});

test('the not-found page', async ({ page }) => {
    await page.goto('/no-such-page');
    await capture(page, 'not-found');
});

test('the session-expired page', async ({ page }) => {
    await page.goto('/session-expired');
    await capture(page, 'session-expired');
});

test('the signed-out page', async ({ page }) => {
    await page.goto('/signed-out');
    await capture(page, 'signed-out');
});

test('no response is stored by a cache', async ({ page }) => {
    const answer = await page.goto('/');
    expect(answer?.headers()['cache-control']).toBe('no-store');
});

test('every script runs by its nonce', async ({ page }) => {
    const answer = await page.goto('/');
    const policy = answer?.headers()['content-security-policy'] ?? '';
    expect(policy).toContain("script-src 'nonce-");
    expect(policy).not.toContain("'unsafe-eval'");
});

test('the code systems list', async ({ page }) => {
    await page.goto('/code-systems');
    await expect(page.getByRole('heading', { level: 1, name: 'Code systems' })).toBeVisible();
    // The TerminologyCapabilities of R4B says nothing about how much of a code system the root holds.
    await expect(page.getByRole('columnheader', { name: 'Content' })).toHaveCount(0);
    await capture(page, 'code-systems');
});

test('a code system', async ({ page }) => {
    await page.goto(`/code-system?url=${encodeURIComponent('https://ferroterm.eu/fhir/CodeSystem/e2e-taxonomy')}`);
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    await capture(page, 'code-system');
});
