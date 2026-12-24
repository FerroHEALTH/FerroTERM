// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { expect, test } from '@playwright/test';

import { capture } from './capture';

/** The invented taxonomy the server loads from `e2e/fixtures/codesystems`. */
const TAXONOMY = encodeURIComponent('https://ferroterm.eu/fhir/CodeSystem/e2e-taxonomy');

/** The invented value set over it. */
const ALL = encodeURIComponent('https://ferroterm.eu/fhir/ValueSet/e2e-taxonomy-all');

test('the operations runner before a run', async ({ page }) => {
    await page.goto('/operations');
    await expect(page.getByRole('heading', { level: 1, name: 'Operations' })).toBeVisible();
    await capture(page, 'operations');
});

test('a lookup', async ({ page }) => {
    await page.goto(`/operations?op=lookup&system=${TAXONOMY}&code=ca-leaf`);
    await expect(page.getByText('Found')).toBeVisible();
    await capture(page, 'operations-lookup');
});

test('a validation of a code the system does not hold', async ({ page }) => {
    await page.goto(`/operations?op=validate-code&system=${TAXONOMY}&code=no-such-code`);
    await expect(page.getByText('Not valid')).toBeVisible();
    await capture(page, 'operations-validate');
});

test('a subsumption', async ({ page }) => {
    await page.goto(`/operations?op=subsumes&system=${TAXONOMY}&code=aa-root&codeB=ca-leaf`);
    await expect(page.getByText('A subsumes B')).toBeVisible();
    await capture(page, 'operations-subsumes');
});

test('an expansion', async ({ page }) => {
    await page.goto(`/operations?op=expand&url=${ALL}`);
    await expect(page.getByText('Expanded')).toBeVisible();
    await capture(page, 'operations-expand');
});

test('a translation', async ({ page }) => {
    await page.goto(`/translate?system=${TAXONOMY}&code=ca-leaf`);
    await expect(page.getByRole('cell', { name: 'ta-first', exact: true })).toBeVisible();
    await expect(page.getByText(/so the code 'ta-first' has not been validated/)).toBeVisible();
    const run = page.getByRole('button', { name: 'Translate', exact: true });
    const card = page.locator('[data-slot="card"]').filter({ has: run });
    const [button, frame] = [await run.boundingBox(), await card.boundingBox()];
    expect((button?.x ?? 0) + (button?.width ?? 0), 'the form stays within its card').toBeLessThanOrEqual(
        (frame?.x ?? 0) + (frame?.width ?? 0),
    );
    await capture(page, 'translate');
});

test('the command menu finds records', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByRole('heading', { level: 1, name: 'Overview' })).toBeVisible();
    await page.keyboard.press('ControlOrMeta+k');
    await page.getByRole('dialog').getByRole('combobox').fill('taxonomy');
    await expect(page.getByRole('option', { name: /Every concept of the shaped taxonomy/ })).toBeVisible();
    await capture(page, 'command-menu-records', { fullPage: false });
});
