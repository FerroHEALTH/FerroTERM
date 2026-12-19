// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { expect, test } from '@playwright/test';

import { capture } from './capture';
import { OPERATOR } from './operator';

/** The invented taxonomy the server loads from `e2e/fixtures/codesystems`. */
const TAXONOMY = 'https://ferroterm.eu/fhir/CodeSystem/e2e-taxonomy';

/** An invented value set the screens store through the server's REST API, so the composer has one to open. */
const SERVER = 'http://127.0.0.1:18080/r4b/ValueSet/e2e-editable-vs';

/** The editable value set at one title, as a page of the server's own REST API stores it. */
function editable(title: string) {
    return {
        resourceType: 'ValueSet',
        id: 'e2e-editable-vs',
        url: 'https://ferroterm.eu/fhir/ValueSet/e2e-editable-vs',
        name: 'E2eEditableVs',
        title,
        status: 'draft',
        publisher: 'Example Hospital',
        compose: {
            include: [
                { system: TAXONOMY, filter: [{ property: 'concept', op: 'is-a', value: 'ba-branch' }] },
                { system: TAXONOMY, concept: [{ code: 'cb-leaf' }] },
            ],
            exclude: [{ system: TAXONOMY, concept: [{ code: 'ca-leaf' }] }],
        },
    };
}

test('the value sets list', async ({ page }) => {
    await page.goto('/value-sets');
    await expect(page.getByRole('heading', { level: 1, name: 'Value sets' })).toBeVisible();
    await capture(page, 'value-sets');
});

test('a loaded value set and its expansion', async ({ page }) => {
    await page.goto('/value-set?id=e2e-taxonomy-all');
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    await capture(page, 'value-set');
    await page.goto('/value-set?id=e2e-taxonomy-all&tab=expansion');
    await expect(page.getByRole('cell', { name: 'ca-leaf' })).toBeVisible();
    await capture(page, 'value-set-expansion');
    await page.goto('/value-set?id=e2e-taxonomy-all&tab=json');
    await expect(page.locator('pre')).toContainText('e2e-taxonomy-all');
    await capture(page, 'value-set-json');
});

test.describe('signed in', () => {
    test.use({ storageState: OPERATOR });

    test.beforeEach(async ({ request }) => {
        for (const title of ['Editable draft', 'Editable example']) {
            const stored = await request.put(SERVER, {
                headers: { 'content-type': 'application/fhir+json' },
                data: editable(title),
            });
            expect(stored.ok()).toBe(true);
        }
    });

    test('a stored value set offers its edits', async ({ page }) => {
        await page.goto('/value-set?id=e2e-editable-vs');
        await expect(page.getByRole('heading', { level: 1, name: 'Editable example' })).toBeVisible();
        await expect(page.getByRole('button', { name: 'Edit definition' })).toBeVisible();
        await capture(page, 'value-set-stored');
    });

    test('the composer and its preview', async ({ page }) => {
        await page.goto('/value-set/edit?id=e2e-editable-vs');
        await expect(page.getByRole('heading', { level: 1, name: 'Edit Editable example' })).toBeVisible();
        const preview = page.getByRole('region', { name: 'Preview' });
        await expect(preview).toHaveAttribute('data-state', 'done');
        await capture(page, 'value-set-composer');
        await expect(preview.getByText('cb-leaf')).toBeVisible();
    });

    test('a clause that breaks vsd-3 is named on the clause', async ({ page }) => {
        await page.goto('/value-set/edit?id=e2e-editable-vs');
        await expect(page.getByRole('heading', { level: 1, name: 'Edit Editable example' })).toBeVisible();
        await page.getByRole('button', { name: 'Add a code' }).first().click();
        await page.getByRole('textbox', { name: 'Code 1' }).first().fill('cb-leaf');
        await expect(page.getByRole('alert').filter({ hasText: 'vsd-3' })).toBeVisible();
        await capture(page, 'value-set-composer-invalid');
    });

    test('a new value set from a concept', async ({ page }) => {
        await page.goto(`/hierarchy?system=${encodeURIComponent(TAXONOMY)}&code=ca-leaf`);
        await page.getByRole('button', { name: 'Add to a value set' }).click();
        await expect(page.getByRole('heading', { level: 1, name: 'New value set' })).toBeVisible();
        await expect(page.getByRole('textbox', { name: 'Code 1' })).toHaveValue('ca-leaf');
        await expect(page.getByText(/errors? to fix/)).toHaveCount(0);
        await capture(page, 'value-set-new');
    });

    test('a new value set names its errors only once it is sent', async ({ page }) => {
        await page.goto('/value-set/new');
        await expect(page.getByRole('heading', { level: 1, name: 'New value set' })).toBeVisible();
        await expect(page.getByText(/errors? to fix/)).toHaveCount(0);
        await page.getByRole('button', { name: 'Create value set' }).click();
        await expect(page.getByText('2 errors to fix')).toBeVisible();
    });

    test('the delete asks for the name first', async ({ page }) => {
        await page.goto('/value-set?id=e2e-editable-vs');
        await page.getByRole('button', { name: 'More actions' }).click();
        await page.getByRole('menuitem', { name: 'Delete…' }).click();
        const dialog = page.getByRole('alertdialog');
        await expect(dialog).toBeVisible();
        await expect(dialog.getByRole('button', { name: 'Delete value set' })).toBeDisabled();
        await capture(page, 'value-set-delete', { fullPage: false });
    });

    test('the history list', async ({ page }) => {
        await page.goto('/history');
        await expect(page.getByRole('heading', { level: 1, name: 'History' })).toBeVisible();
        await expect(page.getByRole('link', { name: 'Editable example' }).first()).toBeVisible();
        await capture(page, 'history');
    });

    test('a revision compared with the current', async ({ page }) => {
        await page.goto('/history/resource?type=ValueSet&id=e2e-editable-vs');
        await expect(page.getByRole('heading', { level: 1, name: 'History of Editable example' })).toBeVisible();
        await expect(page.getByRole('cell', { name: 'title' })).toBeVisible();
        await capture(page, 'history-compare');
    });
});
