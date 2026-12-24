// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { defineConfig, devices } from '@playwright/test';

// The screens the family's website shows, at double resolution: the console of
// `tests/site/console.toml` over a FerroTERM server that holds the ICD-10-CM index
// `scripts/site/icd10cm-index.sh` builds, run in CI only. The reviewer's screens of
// `playwright.config.ts` stay over their invented code systems.
const root = '../..';

export default defineConfig({
    testDir: 'tests/site',
    outputDir: 'test-results/site',
    fullyParallel: false,
    workers: 1,
    forbidOnly: true,
    reporter: [['list']],
    use: { baseURL: 'http://127.0.0.1:8020', trace: 'retain-on-failure' },
    projects: [
        {
            name: 'site',
            use: { ...devices['Desktop Chrome'], viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 },
        },
        { name: 'site-phone', use: { ...devices['Pixel 7'] } },
    ],
    webServer: [
        {
            command: 'node tests/e2e/provider.ts',
            url: 'http://127.0.0.1:18090/up',
            timeout: 30_000,
            reuseExistingServer: false,
        },
        {
            command: 'rm -f target/site/resources.redb && cargo run --locked -p ferroterm-server',
            cwd: root,
            url: 'http://127.0.0.1:18380/health',
            timeout: 600_000,
            reuseExistingServer: false,
            env: {
                FERROTERM__SERVER__LISTEN: '127.0.0.1:18380',
                FERROTERM__ADMIN__LISTEN: '127.0.0.1:18381',
                FERROTERM__AUTH__ENABLED: 'false',
                FERROTERM__USAGE_REPORT__ENABLED: 'false',
                FERROTERM__TERMINOLOGY__INDEX: 'target/site/index',
                FERROTERM__TERMINOLOGY__RESOURCES: 'target/site/resources.redb',
            },
        },
        {
            command: 'cargo run --locked -p ferroterm-console',
            url: 'http://127.0.0.1:8020/up',
            timeout: 600_000,
            reuseExistingServer: false,
            env: {
                APP_ENV: 'production',
                APP_DEBUG: 'false',
                APP_URL: 'http://127.0.0.1:8020',
                APP_KEY: 'base64:c3ludGhldGljLXNjcmVlbnMta2V5LTMyLWJ5dGVzISE=',
                SERVER_HOST: '127.0.0.1',
                SERVER_PORT: '8020',
                INERTIA_SSR: 'false',
                FERROTERM_CONSOLE_CONFIG: 'tests/site/console.toml',
            },
        },
    ],
});
