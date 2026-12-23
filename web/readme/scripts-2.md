# Scripts, continued

Part of [web — chat surface](../README.md), after [scripts](scripts.md).

```sh
pnpm start         # out/ on :3000 with the image's headers and rewrites (scripts/serve-static.ts); `start:e2e` also forwards /rpc, /public/rpc, /api, /oauth2 to the mock
pnpm test:e2e      # Playwright + axe + Lighthouse (>= 95 accessibility) against the mock orchestrator
pnpm test:e2e:session  # Playwright on a build with the edge's sign-in built in: the session refresh and the sign-in popup (Signing in again)
pnpm test:e2e:browser  # Playwright on a build and a mock that is the issuer (MOCK_BROWSER_AUTH=1): the web's own tokens, DPoP, files as blobs, the policy (Signing in itself)
pnpm test:e2e:system   # Playwright against the REAL orchestrator, see "System tests"
pnpm test:e2e:platform # Playwright on /admin against the REAL Platform API in kind, see "Platform tests"
pnpm catalog:lock [<version>]   # rewrite the UI catalog's lock after a change (see "The UI catalog")
pnpm screens       # the screenshots of e2e/__screens__/ (mock server, production build)
pnpm brand:icons   # regenerate the icons from public/brand/panda.svg (Playwright's Chromium)
```

Playwright uses the browser Playwright pins (`@playwright/test` is pinned exactly; CI runs
`playwright install --with-deps chromium`).
