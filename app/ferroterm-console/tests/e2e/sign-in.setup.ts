// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { expect, test as setup } from '@playwright/test';

import { OPERATOR } from './operator';

// The provider of `provider.ts` signs the operator in at once, so the sign-in is the round trip
// through `/login`, `/authorize` and `/auth/callback` back to the overview.
setup('the operator signs in', async ({ page }) => {
    await page.goto('/login');
    await expect(page.getByRole('heading', { level: 1, name: 'Overview' })).toBeVisible();
    await page.context().storageState({ path: OPERATOR });
});
