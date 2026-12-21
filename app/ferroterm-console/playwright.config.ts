// SPDX-FileCopyrightText: Cadasto B.V.
// SPDX-License-Identifier: BUSL-1.1

import { defineConfig, devices } from '@playwright/test';

// The console over a FerroTERM server that loads the invented code systems under
// `e2e/fixtures/codesystems` and the sync service over the invented releases of `e2e/fixtures/index`,
// signed in at the loopback provider of `tests/e2e/provider.ts`, and a second console of
// `tests/e2e/console-reader.toml` over an empty server for the states the first never reaches,
// run in CI only: no browser runs on a shared machine. The screenshots under `screens/` are the
// pages a reviewer checks against the design.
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
                FERROTERM__ADMIN__LISTEN: '127.0.0.1:18081',
                FERROTERM__AUTH__ENABLED: 'false',
                FERROTERM__USAGE_REPORT__ENABLED: 'false',
                FERROTERM__TERMINOLOGY__CODE_SYSTEMS: 'e2e/fixtures/codesystems',
                FERROTERM__TERMINOLOGY__RESOURCES: 'target/screens/resources.redb',
            },
        },
        {
            // The sync service over a copy of the invented release index and the record of its
            // import, so an import or a stop never writes into the fixture.
            command:
                'rm -rf target/screens/sync && mkdir -p target/screens/sync/staging target/screens/sync/resources ' +
                '&& cp -R e2e/fixtures/index target/screens/sync/index && cp -R e2e/fixtures/records target/screens/sync/records ' +
                '&& cargo run --locked -p ferroterm-sync',
            cwd: root,
            url: 'http://127.0.0.1:18181/health',
            timeout: 600_000,
            reuseExistingServer: false,
            env: {
                FERROTERM_SYNC__LISTEN: '127.0.0.1:18181',
                FERROTERM_SYNC__AUTH__ENABLED: 'false',
                FERROTERM_SYNC__ACTIVATION: 'manual',
                FERROTERM_SYNC__INDEX_ROOT: 'target/screens/sync/index',
                FERROTERM_SYNC__RESOURCES: 'target/screens/sync/resources',
                FERROTERM_SYNC__STAGING: 'target/screens/sync/staging',
                FERROTERM_SYNC__RECORDS: 'target/screens/sync/records',
                FERROTERM_SYNC__STATE: 'target/screens/sync/state',
            },
        },
        {
            // The empty server of the second console: no code system, no stored resource.
            command:
                'rm -rf target/screens/empty && mkdir -p target/screens/empty && cargo run --locked -p ferroterm-server',
            cwd: root,
            url: 'http://127.0.0.1:18280/health',
            timeout: 600_000,
            reuseExistingServer: false,
            env: {
                FERROTERM__SERVER__LISTEN: '127.0.0.1:18280',
                FERROTERM__ADMIN__LISTEN: '127.0.0.1:18281',
                FERROTERM__AUTH__ENABLED: 'false',
                FERROTERM__USAGE_REPORT__ENABLED: 'false',
                FERROTERM__TERMINOLOGY__RESOURCES: 'target/screens/empty/resources.redb',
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
        {
            // The second console, for the empty, forbidden and unavailable states.
            command: 'cargo run --locked -p ferroterm-console',
            url: 'http://127.0.0.1:8010/up',
            timeout: 600_000,
            reuseExistingServer: false,
            env: {
                APP_ENV: 'production',
                APP_DEBUG: 'false',
                APP_URL: 'http://127.0.0.1:8010',
                APP_KEY: 'base64:c3ludGhldGljLXJlYWRlci1rZXktMzItYnl0ZXMhISE=',
                SERVER_HOST: '127.0.0.1',
                SERVER_PORT: '8010',
                INERTIA_SSR: 'false',
                OTEL_SDK_DISABLED: 'true',
                FERROTERM_CONSOLE_CONFIG: 'tests/e2e/console-reader.toml',
            },
        },
    ],
});
