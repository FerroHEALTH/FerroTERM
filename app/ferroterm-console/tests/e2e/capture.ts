// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

/**
 * Saves the page as `screens/<project>/<name>.png` and holds it to WCAG 2.2 AA. An open menu is
 * captured in the viewport: a full-page capture resizes the page, which closes it.
 *
 * A full-page capture is taken from the top of the page, as a reader opens it: taken while a step
 * left the page scrolled, the sticky sidebar and top bar would be drawn part way down the image.
 *
 * The capture first waits for every finite animation and transition to end or be cancelled (a
 * spinner runs on), so a toast that fades in is drawn, and its contrast measured, at rest.
 */
export async function capture(page: Page, name: string, { fullPage = true }: { fullPage?: boolean } = {}) {
    await page.waitForLoadState('networkidle');
    if (fullPage) {
        await page.evaluate(() => window.scrollTo({ top: 0, left: 0, behavior: 'instant' }));
        await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(0);
    }
    await page.evaluate(() =>
        Promise.all(
            document
                .getAnimations()
                .filter((animation) => animation.effect?.getComputedTiming().endTime !== Infinity)
                .map((animation) => animation.finished.catch(() => animation)),
        ).then(() => undefined),
    );
    await page.screenshot({ path: `screens/${test.info().project.name}/${name}.png`, fullPage });
    const axe = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze();
    expect(axe.violations, `axe on ${name}`).toEqual([]);
}
