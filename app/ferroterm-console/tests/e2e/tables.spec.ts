// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { expect, test, type Page } from '@playwright/test';

/** Every page that draws a table. */
const PAGES = [
    '/',
    '/code-systems',
    '/value-sets',
    '/concept-maps',
    '/concept-map?id=e2e-taxonomy-map',
    '/concepts?q=ca-leaf&mode=code',
    '/value-set?id=e2e-taxonomy-all&tab=expansion',
    '/releases',
    '/release?name=e2e-taxonomy-2026-12',
    '/sync-runs',
    '/history',
    '/audit',
    '/usage?hours=24',
    '/server',
];

/** An invented name of more than 100 characters, the length real records have shown. */
const LONG_NAME =
    'Wilhelmina Theodora van Voorbeeld-Verzonnen tot Nergenshuizen en Elders, also written as Mina Voorbeeld';

/** An invented identifier of 60 characters with no place to break. */
const LONG_ID = 'urn:example:invented:0123456789abcdef0123456789abcdef0123456';

/** Writes the long name and the long id into the first column that wraps, in each table's first two rows. */
async function lengthen(page: Page) {
    await page.locator('[data-slot="table"]').evaluateAll(
        (tables, [name, id]) => {
            for (const table of tables as HTMLTableElement[]) {
                [name, id].forEach((long, index) => {
                    const cells = [...(table.tBodies[0]?.rows[index]?.cells ?? [])];
                    const lead = cells.find(
                        (cell) => !cell.classList.contains('whitespace-nowrap') && cell.innerText.trim(),
                    );
                    if (!lead) return;
                    const texts = document.createTreeWalker(lead, NodeFilter.SHOW_TEXT);
                    const first = texts.nextNode();
                    if (first) first.nodeValue = long;
                });
            }
        },
        [LONG_NAME, LONG_ID] as const,
    );
}

/** The ordinary words a cell breaks inside: only an id or another long unbroken text may break. */
function brokenWords(page: Page): Promise<string[]> {
    return page.locator('[data-slot="table"] :is(th, td)').evaluateAll((cells) =>
        cells.flatMap((cell) => {
            const texts = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT);
            const broken: string[] = [];
            while (texts.nextNode()) {
                for (const word of (texts.currentNode.nodeValue ?? '').matchAll(/(?<!\S)\p{L}{2,12}(?!\S)/gu)) {
                    const range = document.createRange();
                    range.setStart(texts.currentNode, word.index);
                    range.setEnd(texts.currentNode, word.index + word[0].length);
                    const lines = new Set([...range.getClientRects()].map((rect) => Math.round(rect.top)));
                    if (lines.size > 1) broken.push(word[0]);
                }
            }
            return broken;
        }),
    );
}

/** Scrolls every table to its last column and its last row, and the page to its end. */
async function toFarCorner(page: Page) {
    await page.evaluate(async () => {
        const drawn = () =>
            new Promise((done) => {
                requestAnimationFrame(() => requestAnimationFrame(done));
            });
        // A table measures its new place first, and only then scrolls or not.
        await drawn();
        for (const box of document.querySelectorAll('[data-slot="table-container"]'))
            box.scrollTo({ left: box.scrollWidth, top: box.scrollHeight, behavior: 'instant' });
        window.scrollTo({ left: 1e6, top: 1e6, behavior: 'instant' });
        await drawn();
    });
}

for (const path of PAGES) {
    test(`the tables of ${path} hold a long name and a long id`, async ({ page, isMobile }, info) => {
        await page.goto(path);
        await expect(page.locator('[data-slot="table"]').first()).toBeVisible();
        await page.waitForLoadState('networkidle');
        await lengthen(page);
        const slug = path.replaceAll(/[^a-z0-9]+/gi, '-').replaceAll(/^-|-$/g, '') || 'overview';
        for (const width of isMobile ? [0] : [1280, 1508]) {
            if (width) await page.setViewportSize({ width, height: 640 });
            await toFarCorner(page);
            const spill = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
            expect(spill, `the page is no wider than its screen at ${width || 'phone'} px`).toBeLessThanOrEqual(0);
            expect(await brokenWords(page), 'no ordinary word breaks inside a cell').toEqual([]);
            await page.screenshot({
                path: `screens/${info.project.name}/long-text/${slug}-${width || 'phone'}.png`,
            });
        }
    });
}
