// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

/**
 * Saves the page as `screens/<project>/<name>.png` in the light theme and as `<name>-dark.png` in
 * the dark theme, and holds each to WCAG 2.2 AA. The page follows the reader's system theme, so
 * the dark capture is the same page under `prefers-color-scheme: dark`, an open menu or dialog
 * still open. An open menu is captured in the viewport: a full-page capture resizes the page,
 * which closes it.
 *
 * A full-page capture is taken from the top of the page, as a reader opens it: taken while a step
 * left the page scrolled, the sticky sidebar and top bar would be drawn part way down the image.
 */
export async function capture(page: Page, name: string, { fullPage = true }: { fullPage?: boolean } = {}) {
    await page.waitForLoadState('networkidle');
    if (fullPage) {
        await page.evaluate(() => window.scrollTo({ top: 0, left: 0, behavior: 'instant' }));
        await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(0);
    }
    await shoot(page, name, fullPage);
    await page.emulateMedia({ colorScheme: 'dark' });
    await expect(page.locator('html'), `${name} follows the dark theme`).toHaveClass(/\bdark\b/);
    await shoot(page, `${name}-dark`, fullPage);
    await page.emulateMedia({ colorScheme: 'light' });
    await expect(page.locator('html')).not.toHaveClass(/\bdark\b/);
}

/**
 * Saves one capture and runs axe over it. It first waits for every finite animation and
 * transition to end or be cancelled (a spinner runs on), so a toast that fades in, or a colour
 * that changes with the theme, is drawn and its contrast measured at rest. A page taller than the
 * screen with a phone action bar is drawn in a screen as tall as the page, so the sticky bar sits
 * after the last card as on the canvas, where a capture at the first screen's height drew it
 * across a card.
 */
async function shoot(page: Page, name: string, fullPage: boolean) {
    await page.evaluate(() =>
        Promise.all(
            document
                .getAnimations()
                .filter((animation) => animation.effect?.getComputedTiming().endTime !== Infinity)
                .map((animation) => animation.finished.catch(() => animation)),
        ).then(() => undefined),
    );
    const screen = page.viewportSize();
    const height = await page.evaluate(() => document.documentElement.scrollHeight);
    const barred = await page.locator('[data-slot="page-actions"]').first().isVisible();
    const tall = fullPage && barred && screen !== null && height > screen.height;
    if (tall) await page.setViewportSize({ width: screen.width, height });
    // A sheet or a dialog that still slides in is drawn where it comes to rest.
    await page.screenshot({
        path: `screens/${test.info().project.name}/${name}.png`,
        fullPage,
        animations: 'disabled',
    });
    if (tall) await page.setViewportSize(screen);
    // One title at most, and no heading level skipped on the way down (WCAG 2.2 SC 1.3.1), in the page
    // or in the dialog over it.
    const levels = await page.evaluate(() =>
        [...document.querySelectorAll('h1, h2, h3, h4, h5, h6')]
            .filter((heading) => heading.checkVisibility() && !heading.closest('[aria-hidden="true"], [inert]'))
            .map((heading) => ({ level: Number(heading.tagName.slice(1)), text: heading.textContent })),
    );
    expect(levels.filter(({ level }) => level === 1).length, `one title on ${name}`).toBeLessThanOrEqual(1);
    const jumps = levels.filter(({ level }, at) => level > (levels[at - 1]?.level ?? 1) + 1);
    expect(jumps, `headings of ${name} that skip a level`).toEqual([]);
    const axe = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze();
    expect(axe.violations, `axe on ${name}`).toEqual([]);
}
