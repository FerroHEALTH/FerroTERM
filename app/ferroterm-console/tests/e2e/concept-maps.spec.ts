// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { expect, test } from '@playwright/test';

import { capture } from './capture';
import { OPERATOR } from './operator';

/** The invented taxonomy the server loads from `e2e/fixtures/codesystems`. */
const TAXONOMY = 'https://ferroterm.eu/fhir/CodeSystem/e2e-taxonomy';

/** The invented target system the loaded map maps to. */
const TARGET = 'https://ferroterm.eu/fhir/CodeSystem/e2e-taxonomy-target';

/** An invented concept map the screens store through the server's REST API, so the editor has one to open. */
const SERVER = 'http://127.0.0.1:18080/r4b/ConceptMap/e2e-editable-map';

/** The editable concept map, as a page of the server's own REST API stores it. */
const editable = {
    resourceType: 'ConceptMap',
    id: 'e2e-editable-map',
    url: 'https://ferroterm.eu/fhir/ConceptMap/e2e-editable-map',
    name: 'E2eEditableMap',
    title: 'Editable map',
    status: 'draft',
    publisher: 'Example Hospital',
    group: [
        {
            source: TAXONOMY,
            target: TARGET,
            element: [
                { code: 'ba-branch', target: [{ code: 'ta-branch', equivalence: 'equivalent' }] },
                { code: 'cb-leaf', target: [{ code: 'ta-second', equivalence: 'wider' }] },
            ],
        },
    ],
};

test('the concept maps list', async ({ page }) => {
    await page.goto('/concept-maps');
    await expect(page.getByRole('heading', { level: 1, name: 'Concept maps' })).toBeVisible();
    await expect(page.getByRole('link', { name: /A shaped map out of the taxonomy/ })).toBeVisible();
    await capture(page, 'concept-maps');
});

test('a loaded concept map, its mappings, graph and JSON', async ({ page }, info) => {
    await page.goto('/concept-map?id=e2e-taxonomy-map');
    await expect(page.getByRole('heading', { level: 1, name: 'A shaped map out of the taxonomy' })).toBeVisible();
    await expect(page.getByRole('cell', { name: /ca-leaf/ })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Try translate' })).toBeVisible();
    await capture(page, 'concept-map');
    await page.goto('/concept-map?id=e2e-taxonomy-map&tab=graph');
    // The phone draws the graph as its list; the canvas is the wider layout.
    if (info.project.name !== 'phone') {
        await expect(page.locator('.react-flow__node').first()).toBeVisible();
    }
    // Nothing is picked at first, so the whole map is in view with no details over it.
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await capture(page, 'concept-map-graph');
    await page
        .locator('.react-flow__node')
        .filter({ hasText: 'ca-leaf' })
        .or(page.getByRole('treeitem', { name: /ca-leaf/ }))
        .filter({ visible: true })
        .first()
        .click();
    const details = page.getByRole('dialog', { name: 'First leaf' });
    await expect(details).toBeFocused();
    await expect(details.getByText('Mapped to', { exact: true })).toBeVisible();
    await capture(page, 'concept-map-graph-node');
    await details.getByRole('button', { name: 'Close' }).click();
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await page.goto('/concept-map?id=e2e-taxonomy-map&tab=json');
    await expect(page.locator('pre')).toContainText('e2e-taxonomy-map');
    await capture(page, 'concept-map-json');
});

test.describe('signed in', () => {
    test.use({ storageState: OPERATOR });

    test.beforeEach(async ({ request }) => {
        const stored = await request.put(SERVER, {
            headers: { 'content-type': 'application/fhir+json' },
            data: editable,
        });
        expect(stored.ok()).toBe(true);
    });

    test('a stored concept map offers its edits', async ({ page }) => {
        await page.goto('/concept-map?id=e2e-editable-map');
        await expect(page.getByRole('heading', { level: 1, name: 'Editable map' })).toBeVisible();
        await expect(page.getByRole('button', { name: 'Edit mappings' })).toBeVisible();
        await capture(page, 'concept-map-stored');
    });

    test('the editor opens the stored map one row per target', async ({ page }) => {
        await page.goto('/concept-map/edit?id=e2e-editable-map');
        await expect(page.getByRole('heading', { level: 1, name: 'Edit Editable map' })).toBeVisible();
        await expect(page.getByRole('textbox', { name: 'Target code, row 2' })).toHaveValue('ta-second');
        await expect(page.getByText(/errors? to fix/)).toHaveCount(0);
        for (const picker of ['#source-0', '#target-0']) {
            const [field, frame] = await Promise.all([
                page.locator(picker).boundingBox(),
                page
                    .locator('[data-slot="card"]')
                    .filter({ has: page.locator(picker) })
                    .boundingBox(),
            ]);
            expect((field?.x ?? 0) + (field?.width ?? 0)).toBeLessThanOrEqual((frame?.x ?? 0) + (frame?.width ?? 0));
        }
        await capture(page, 'concept-map-editor');
    });

    test('a map saved untouched keeps the rules the form does not edit', async ({ page, request }) => {
        const rule = (value: string) => [{ property: 'urn:oid:2.999.1', value }];
        const address = SERVER.replace(editable.id, 'e2e-ruled-map');
        const stored = await request.put(address, {
            headers: { 'content-type': 'application/fhir+json' },
            data: {
                ...editable,
                id: 'e2e-ruled-map',
                url: 'https://ferroterm.eu/fhir/ConceptMap/e2e-ruled-map',
                title: 'Map with rules by age',
                group: [
                    {
                        source: TAXONOMY,
                        target: TARGET,
                        element: [
                            {
                                code: 'ba-branch',
                                target: [
                                    { code: 'ta-branch', equivalence: 'equivalent', dependsOn: rule('adult') },
                                    { code: 'ta-branch', equivalence: 'wider', dependsOn: rule('child') },
                                ],
                            },
                            { code: 'cb-leaf', target: [{ equivalence: 'unmatched', comment: 'No such target' }] },
                        ],
                    },
                ],
            },
        });
        expect(stored.ok()).toBe(true);
        const group = (await (await request.get(address)).json()).group;
        await page.goto('/concept-map/edit?id=e2e-ruled-map');
        await expect(page.getByText('Kept as it is: dependsOn urn:oid:2.999.1 = child')).toBeVisible();
        await capture(page, 'concept-map-editor-rules');
        await page.getByRole('button', { name: /^Save/ }).click();
        await expect(page.getByRole('heading', { level: 1, name: 'Map with rules by age' })).toBeVisible();
        expect((await (await request.get(address)).json()).group).toEqual(group);
        await expect(page.getByText('Only when urn:oid:2.999.1 is child').filter({ visible: true })).toBeVisible();
        await expect(page.getByText('Equivalent, under a condition').filter({ visible: true })).toBeVisible();
        await capture(page, 'concept-map-rules');
        await page.goto('/concept-map?id=e2e-ruled-map&tab=graph');
        await expect(page.getByRole('heading', { level: 1, name: 'Map with rules by age' })).toBeVisible();
        await capture(page, 'concept-map-rules-graph');
        expect((await request.delete(address)).ok()).toBe(true);
    });

    test('a target without a relationship is named on its row', async ({ page }) => {
        await page.goto('/concept-map/edit?id=e2e-editable-map');
        await page.getByRole('button', { name: 'Add a mapping' }).click();
        await page.getByRole('textbox', { name: 'Source code, row 3' }).fill('ca-leaf');
        await page.getByRole('textbox', { name: 'Target code, row 3' }).fill('ta-first');
        await page.getByRole('button', { name: /^Save/ }).click();
        await expect(page.getByRole('alert').filter({ hasText: 'This target has no relationship' })).toBeVisible();
        await capture(page, 'concept-map-editor-invalid');
    });

    test('a stored map that needs a correction says so when it opens', async ({ page, request }) => {
        const address = 'http://127.0.0.1:18080/r4b/ConceptMap/e2e-uncommented-map';
        const stored = await request.put(address, {
            headers: { 'content-type': 'application/fhir+json' },
            data: {
                ...editable,
                id: 'e2e-uncommented-map',
                url: 'https://ferroterm.eu/fhir/ConceptMap/e2e-uncommented-map',
                title: 'Map without its comment',
                group: [
                    {
                        source: TAXONOMY,
                        target: TARGET,
                        element: [{ code: 'ba-branch', target: [{ code: 'ta-branch', equivalence: 'narrower' }] }],
                    },
                ],
            },
        });
        expect(stored.ok()).toBe(true);
        await page.goto('/concept-map/edit?id=e2e-uncommented-map');
        await expect(page.getByText('This map cannot be saved as it is')).toBeVisible();
        await expect(page.getByText('This relationship needs a comment in this FHIR version.')).toBeVisible();
        await capture(page, 'concept-map-editor-needs');
        expect((await request.delete(address)).ok()).toBe(true);
    });

    test('a new concept map opens with no error before any input', async ({ page }) => {
        await page.goto('/concept-map/new');
        await expect(page.getByRole('heading', { level: 1, name: 'New concept map' })).toBeVisible();
        await expect(page.getByText(/errors? to fix/)).toHaveCount(0);
        await capture(page, 'concept-map-new');
    });

    test('the delete asks for the name first', async ({ page }) => {
        await page.goto('/concept-map?id=e2e-editable-map');
        await page.getByRole('button', { name: 'More actions' }).click();
        await page.getByRole('menuitem', { name: 'Delete…' }).click();
        const dialog = page.getByRole('alertdialog');
        await expect(dialog).toBeVisible();
        await expect(dialog.getByRole('button', { name: 'Delete concept map' })).toBeDisabled();
        await capture(page, 'concept-map-delete', { fullPage: false });
    });
});
