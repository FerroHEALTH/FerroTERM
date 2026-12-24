// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { expect, test } from '@playwright/test';

import { capture } from '../e2e/capture';

/** ICD-10-CM, by the canonical URL HL7 gives it (<https://terminology.hl7.org/ICD.html>). */
const ICD10CM = 'http://hl7.org/fhir/sid/icd-10-cm';

test.beforeEach(async ({ page }) => {
    await page.goto('/login');
    await expect(page.getByRole('heading', { level: 1, name: 'Overview' })).toBeVisible();
});

test('a diagnosis and its place among the others', async ({ page }) => {
    await page.goto(`/hierarchy?system=${encodeURIComponent(ICD10CM)}&code=J45`);
    await expect(page.getByRole('heading', { level: 1, name: 'Asthma', exact: true })).toBeVisible();
    // The phone layout leaves the tree out and walks the hierarchy through the path above the concept.
    if (test.info().project.name === 'site') {
        const tree = page.getByRole('tree', { name: 'Concept hierarchy' });
        await expect(tree.getByText('Mild persistent asthma', { exact: true })).toBeVisible();
    }
    await capture(page, 'site-concept');
});

test('a search for a diagnosis by a word', async ({ page }) => {
    await page.goto(`/concepts?q=migraine&system=${encodeURIComponent(ICD10CM)}`);
    await expect(page.getByText('Migraine', { exact: true }).filter({ visible: true }).first()).toBeVisible();
    await capture(page, 'site-concepts');
});
