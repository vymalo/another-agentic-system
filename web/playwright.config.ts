import { defineConfig, devices } from "@playwright/test";

const CI = Boolean(process.env.CI);

export default defineConfig({
  testDir: "e2e",
  // the screenshots are `pnpm screens` (playwright.screens.config.ts), not a test; the session spec
  // needs a build with the edge's sign-in built in (playwright.session.config.ts), and the browser-auth spec a mock that
  // is the issuer and a build of its own (playwright.browser-auth.config.ts)
  testIgnore: /screens\.spec\.ts|session-refresh\.spec\.ts|browser-auth\.spec\.ts/,
  fullyParallel: true,
  forbidOnly: CI,
  retries: CI ? 1 : 0,
  reporter: CI ? [["list"], ["html", { open: "never" }]] : "list",
  use: {
    // nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
    baseURL: "http://127.0.0.1:3000",
    trace: "on-first-retry",
  },
  webServer: [
    {
      command: "pnpm mock",
      // nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
      url: "http://127.0.0.1:4010/healthz",
      reuseExistingServer: !CI,
    },
    {
      // A production build, so the dev overlay does not skew the accessibility checks.
      command: "pnpm build:e2e && pnpm start:e2e",
      // nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
      url: "http://127.0.0.1:3000",
      timeout: 600_000,
      reuseExistingServer: !CI,
    },
  ],
  projects: [
    { name: "chromium", use: { ...devices["Desktop Chrome"] } },
    {
      name: "mobile",
      use: { ...devices["Pixel 7"] },
      testMatch:
        /create-thread|follow-up|cancel|failure|verification|ci-card|export|quote\.spec|choices|cards\.spec|files\.spec|inline-images|icons\.spec|tools\.spec|agent-menu|registry\.spec|panel|theme\.spec|steps\.spec|step-io|stream\.spec|thinking\.spec|fork\.spec|branches\.spec|regenerate\.spec|answer-view|description\.spec|roles\.spec|steer\.spec|mentions\.spec|sessions\.spec|locale\.spec|tier\.spec|slash-menu\.spec|asks\.spec|questions\.spec|share\.spec|usage\.spec|usage-page\.spec|my-tools\.spec|prompts\.spec|schedules\.spec|keys-page\.spec|team\.spec|admin\.spec|admin-edit\.spec|prompt-composer\.spec|rail\.spec|search\.spec|delete\.spec|delete-account\.spec|code-math\.spec|plan\.spec|components-[a-z]+\.spec|speech\.spec|shortcuts\.spec/,
    },
  ],
});
