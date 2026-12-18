// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { defineConfig, devices } from '@playwright/test';

// The console over a FerroTERM server that loads the invented code systems under
// `e2e/fixtures/codesystems`, signed in at the loopback provider of `tests/e2e/provider.ts`,
// run in CI only: no browser runs on a shared machine. The
// screenshots under `screens/` are the pages a reviewer checks against the design.
const root = '../..';

export default defineConfig({
    testDir: 'tests/e2e',
    outputDir: 'test-results',
    fullyParallel: false,
    workers: 1,
    forbidOnly: true,
    reporter: [['list'], ['html', { open: 'never' }]],
    use: { baseURL: 'http://127.0.0.1:8000', trace: 'retain-on-failure' },
    projects: [
        { name: 'sign-in', testMatch: /sign-in\.setup\.ts/ },
        {
            name: 'desktop',
            use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } },
            dependencies: ['sign-in'],
        },
        { name: 'phone', use: { ...devices['Pixel 7'] }, dependencies: ['sign-in'] },
    ],
    webServer: [
        {
            command: 'node tests/e2e/provider.ts',
            url: 'http://127.0.0.1:18090/up',
            timeout: 30_000,
            reuseExistingServer: false,
        },
        {
            command: 'mkdir -p target/screens && cargo run --locked -p ferroterm-server',
            cwd: root,
            url: 'http://127.0.0.1:18080/health',
            timeout: 600_000,
            reuseExistingServer: false,
            env: {
                FERROTERM__SERVER__LISTEN: '127.0.0.1:18080',
                FERROTERM__AUTH__ENABLED: 'false',
                FERROTERM__USAGE_REPORT__ENABLED: 'false',
                FERROTERM__TERMINOLOGY__CODE_SYSTEMS: 'e2e/fixtures/codesystems',
                FERROTERM__TERMINOLOGY__RESOURCES: 'target/screens/resources.redb',
            },
        },
        {
            command: 'cargo run --locked -p ferroterm-console',
            url: 'http://127.0.0.1:8000/up',
            timeout: 600_000,
            reuseExistingServer: false,
            env: {
                APP_ENV: 'production',
                APP_DEBUG: 'false',
                APP_URL: 'http://127.0.0.1:8000',
                APP_KEY: 'base64:c3ludGhldGljLXNjcmVlbnMta2V5LTMyLWJ5dGVzISE=',
                SERVER_HOST: '127.0.0.1',
                SERVER_PORT: '8000',
                INERTIA_SSR: 'false',
                OTEL_SDK_DISABLED: 'true',
                FERROTERM_CONSOLE_CONFIG: 'tests/e2e/console.toml',
            },
        },
    ],
});
