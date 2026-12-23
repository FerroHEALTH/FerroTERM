// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { expect, test } from '@playwright/test';

import { capture } from './capture';
import { OPERATOR } from './operator';

/** The invented taxonomy the server loads from `e2e/fixtures/codesystems`. */
const TAXONOMY = 'https://ferroterm.eu/fhir/CodeSystem/e2e-taxonomy';

/** An invented code system the screens store through the server's REST API, so the editor has one to open. */
const EDITABLE = 'https://ferroterm.eu/fhir/CodeSystem/e2e-editable';

/** The server's own address, which the screens write the editable system to. */
const SERVER = 'http://127.0.0.1:18080/r4b/CodeSystem/e2e-editable';

/** The editable system, as a page of the server's own REST API stores it. */
function editable(display: string) {
    return {
        resourceType: 'CodeSystem',
        id: 'e2e-editable',
        url: EDITABLE,
        name: 'E2eEditable',
        title: 'Editable example',
        status: 'draft',
        content: 'complete',
        caseSensitive: true,
        hierarchyMeaning: 'is-a',
        property: [
            { code: 'colour', type: 'string', description: 'What colour the sign has' },
            { code: 'status', type: 'code', description: 'Whether the ward is open' },
        ],
        concept: [
            { code: 'one', display },
            {
                code: 'two',
                display: 'Second example, with a name as long as the names of real wards are',
                property: [{ code: 'status', valueCode: 'open' }],
                concept: [{ code: 'two-below', display: 'An example that stands under the second' }],
            },
        ],
    };
}

test('the concept search by words', async ({ page }) => {
    await page.goto(`/concepts?q=leaf&system=${encodeURIComponent(TAXONOMY)}`);
    await expect(page.getByRole('heading', { level: 1, name: 'Concepts' })).toBeVisible();
    await expect(page.getByRole('cell', { name: 'cb-leaf' })).toBeVisible();
    await capture(page, 'concepts');
});

test('the concept search by code', async ({ page }) => {
    await page.goto('/concepts?q=ca-leaf&mode=code');
    await expect(page.getByRole('cell', { name: 'ca-leaf' })).toBeVisible();
    await capture(page, 'concepts-code');
});

test('the concept search by expression', async ({ page }) => {
    await page.goto(`/concepts?mode=ecl&system=${encodeURIComponent(TAXONOMY)}`);
    await expect(page.getByRole('radio', { name: 'ECL' })).toBeChecked();
    await capture(page, 'concepts-ecl');
});

test('a concept in a sheet over the search', async ({ page }) => {
    await page.goto(`/concepts?q=leaf&preview=${encodeURIComponent(`${TAXONOMY}|ca-leaf`)}`);
    await expect(page.getByRole('dialog')).toBeVisible();
    await capture(page, 'concept-sheet', { fullPage: false });
});

test('a concept in its hierarchy', async ({ page }) => {
    await page.goto(`/hierarchy?system=${encodeURIComponent(TAXONOMY)}&code=ca-leaf`);
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    // The phone layout leaves the tree out and walks the hierarchy through the path above the concept.
    if (test.info().project.name !== 'phone') {
        await expect(page.getByRole('tree', { name: 'Concept hierarchy' })).toBeVisible();
    }
    await capture(page, 'concept');
});

test('the hierarchy before a code system is chosen', async ({ page }) => {
    await page.goto('/hierarchy');
    await expect(page.getByRole('heading', { level: 1, name: 'Concept hierarchy' })).toBeVisible();
    await capture(page, 'hierarchy');
});

test.describe('signed in', () => {
    test.use({ storageState: OPERATOR });

    test.beforeEach(async ({ request }) => {
        const stored = await request.put(SERVER, {
            headers: { 'content-type': 'application/fhir+json' },
            data: editable('First example'),
        });
        expect(stored.ok()).toBe(true);
    });

    test('the code system editor', async ({ page, request }) => {
        await page.goto(`/code-system/edit?url=${encodeURIComponent(EDITABLE)}`);
        await expect(page.getByRole('heading', { level: 1, name: 'Edit Editable example' })).toBeVisible();
        await expect(page.getByRole('combobox', { name: 'Parent two-below' })).toHaveValue('two');
        await capture(page, 'code-system-editor');
        await page.getByRole('combobox', { name: 'Parent two', exact: true }).fill('two-below');
        await page.getByRole('button', { name: /^Save/ }).click();
        await expect(page.getByText('The concept would stand under itself.').first()).toBeVisible();
        await capture(page, 'code-system-editor-circle');
        await page.getByRole('combobox', { name: 'Parent two', exact: true }).fill('');
        await page.getByRole('textbox', { name: 'Display one' }).fill('One change');
        await page.getByRole('button', { name: /^Save/ }).click();
        await expect(page).toHaveURL(/\/code-system\?url=/);
        const stored = (await (await request.get(SERVER)).json()) as Record<string, unknown>;
        const expected = editable('One change');
        for (const element of ['concept', 'property', 'hierarchyMeaning', 'caseSensitive', 'title'] as const) {
            expect(stored[element]).toEqual(expected[element]);
        }
    });

    test('a new code system with its first concept', async ({ page, request }) => {
        const url = `https://ferroterm.eu/fhir/CodeSystem/e2e-made-${test.info().project.name}`;
        await page.goto('/code-systems');
        await page.getByRole('button', { name: 'New code system' }).click();
        await expect(page.getByRole('heading', { level: 1, name: 'New code system' })).toBeVisible();
        await page.getByLabel('Name', { exact: true }).fill('Local procedure codes');
        await page.getByLabel('Canonical URL').fill(EDITABLE);
        await page.getByRole('button', { name: 'Add a concept' }).click();
        await page.getByRole('textbox', { name: 'Code', exact: true }).fill('one');
        await page.getByRole('textbox', { name: 'Display one' }).fill('First procedure');
        await page.getByRole('button', { name: 'Save', exact: true }).click();
        await expect(page.getByText('This server has a code system with this URL already.')).toBeVisible();
        await expect(page.getByRole('textbox', { name: 'Display one' })).toHaveValue('First procedure');
        await capture(page, 'code-system-new');
        await page.getByLabel('Canonical URL').fill(url);
        await page.getByRole('button', { name: 'Save', exact: true }).click();
        await expect(page.getByRole('heading', { level: 1, name: 'Local procedure codes' })).toBeVisible();
        const found = await request.get(`http://127.0.0.1:18080/r4b/CodeSystem?url=${encodeURIComponent(url)}`);
        const id = ((await found.json()) as { entry: { resource: { id: string } }[] }).entry[0]?.resource.id;
        expect((await request.delete(`http://127.0.0.1:18080/r4b/CodeSystem/${id}`)).ok()).toBe(true);
    });

    test('a new code system with its first concept', async ({ page, request }) => {
        const url = `https://ferroterm.eu/fhir/CodeSystem/e2e-made-${test.info().project.name}`;
        await page.goto('/code-systems');
        await page.getByRole('button', { name: 'New code system' }).click();
        await expect(page.getByRole('heading', { level: 1, name: 'New code system' })).toBeVisible();
        await page.getByLabel('Name', { exact: true }).fill('Local procedure codes');
        await page.getByLabel('Canonical URL').fill(EDITABLE);
        await page.getByRole('button', { name: 'Add a concept' }).click();
        await page.getByRole('textbox', { name: 'Code', exact: true }).fill('one');
        await page.getByRole('textbox', { name: 'Display one' }).fill('First procedure');
        await page.getByRole('button', { name: 'Save', exact: true }).click();
        await expect(page.getByText('This server has a code system with this URL already.')).toBeVisible();
        await expect(page.getByRole('textbox', { name: 'Display one' })).toHaveValue('First procedure');
        await capture(page, 'code-system-new');
        await page.getByLabel('Canonical URL').fill(url);
        await page.getByRole('button', { name: 'Save', exact: true }).click();
        await expect(page.getByRole('heading', { level: 1, name: 'Local procedure codes' })).toBeVisible();
        const found = await request.get(`http://127.0.0.1:18080/r4b/CodeSystem?url=${encodeURIComponent(url)}`);
        const id = ((await found.json()) as { entry: { resource: { id: string } }[] }).entry[0]?.resource.id;
        expect((await request.delete(`http://127.0.0.1:18080/r4b/CodeSystem/${id}`)).ok()).toBe(true);
    });

    test('a save someone overtook keeps the draft and names their version', async ({ page, request }) => {
        await page.goto(`/code-system/edit?url=${encodeURIComponent(EDITABLE)}`);
        await expect(page.getByRole('heading', { level: 1, name: 'Edit Editable example' })).toBeVisible();
        const overtaken = await request.put(SERVER, {
            headers: { 'content-type': 'application/fhir+json' },
            data: editable('Changed elsewhere'),
        });
        expect(overtaken.ok()).toBe(true);
        await page.getByRole('textbox', { name: 'Display one' }).fill('My change');
        await page.getByRole('button', { name: /^Save/ }).click();
        await expect(page.getByRole('alert').filter({ hasText: 'while you were editing' })).toBeVisible();
        await expect(page.getByRole('textbox', { name: 'Display one' })).toHaveValue('My change');
        await capture(page, 'code-system-editor-conflict');
    });
});

test('a concept with more children than a page holds', async ({ page, request }) => {
    const id = `e2e-wide-${test.info().project.name}`;
    const url = `https://ferroterm.eu/fhir/CodeSystem/${id}`;
    const address = `http://127.0.0.1:18080/r4b/CodeSystem/${id}`;
    const stored = await request.put(address, {
        headers: { 'content-type': 'application/fhir+json' },
        data: {
            resourceType: 'CodeSystem',
            id,
            url,
            name: 'E2eWide',
            title: 'Wide example',
            status: 'draft',
            content: 'complete',
            hierarchyMeaning: 'is-a',
            concept: [
                {
                    code: 'top',
                    display: 'Procedure on the musculoskeletal system or its connective tissue',
                    concept: Array.from({ length: 120 }, (_, at) => ({
                        code: `child-${String(at + 1).padStart(3, '0')}`,
                        display: `Example procedure number ${at + 1}`,
                    })),
                },
            ],
        },
    });
    expect(stored.ok()).toBe(true);
    await page.goto(`/hierarchy?system=${encodeURIComponent(url)}&code=top`);
    if (test.info().project.name !== 'phone') {
        await expect(page.getByRole('list', { name: 'Not in the tree' })).toContainText('100 of the 120 children');
    }
    await page.getByRole('tab', { name: 'Children' }).click();
    await expect(page.getByText('1 to 100 of 120')).toBeVisible();
    await page.getByRole('link', { name: 'Next', exact: true }).click();
    await expect(page.getByText('101 to 120 of 120')).toBeVisible();
    await expect(page.getByRole('tab', { name: 'Children' })).toHaveAttribute('aria-selected', 'true');
    await capture(page, 'concept-children');
    expect((await request.delete(address)).ok()).toBe(true);
});
