import { defineConfig, devices } from "@playwright/test";
import { EDGE } from "./e2e-platform/env";

/**
 * The admin area against the REAL Platform API and its operator, in the kind cluster of
 * `cargo xtask cluster platform-up` (web/readme/platform-tests.md). The orchestrator stays the mock's: the admin area
 * asks it only who is signed in.
 */
const CI = Boolean(process.env.CI);

export default defineConfig({
  testDir: "e2e-platform",
  // one cluster, one namespace: the tests share it
  workers: 1,
  fullyParallel: false,
  retries: 0,
  forbidOnly: CI,
  // an agent becomes ready, stops or goes in the time the operator and the kubelet take
  timeout: 180_000,
  expect: { timeout: 15_000 },
  reporter: "list",
  use: {
    // nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
    baseURL: "http://127.0.0.1:3000",
    actionTimeout: 15_000,
    trace: "off",
  },
  webServer: [
    {
      command: "pnpm mock",
      // nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
      url: "http://127.0.0.1:4010/healthz",
      reuseExistingServer: !CI,
    },
    {
      command: "pnpm exec tsx e2e-platform/edge.ts",
      url: `${EDGE}/healthz`,
      reuseExistingServer: !CI,
    },
    {
      command: `pnpm build:e2e && pnpm exec tsx scripts/serve-static.ts --dir out --port 3000 --api ${EDGE}`,
      // nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
      url: "http://127.0.0.1:3000",
      timeout: 600_000,
      reuseExistingServer: !CI,
    },
  ],
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"] } }],
});
