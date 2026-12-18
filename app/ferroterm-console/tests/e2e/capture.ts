// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

/** Saves the page as `screens/<project>/<name>.png` and holds it to WCAG 2.2 AA. */
export async function capture(page: Page, name: string) {
    await page.waitForLoadState('networkidle');
    await page.screenshot({ path: `screens/${test.info().project.name}/${name}.png`, fullPage: true });
    const axe = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze();
    expect(axe.violations, `axe on ${name}`).toEqual([]);
}
