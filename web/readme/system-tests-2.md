# System tests, continued

Part of [System tests](system-tests.md).

| Port | What |
|---|---|
| 3100 | the app (`pnpm build:system`, then `scripts/serve-static.ts`, which forwards `/rpc`, `/public/rpc` and `/api` to the orchestrator) |
| 8080 | the orchestrator |
| 4020 | fake-agent control: `POST /__control/{coder,plain}/release-gate`, `GET /__control/{coder,plain}/calls` |
| 4021, 4022 | the `coder` (with release channels) and `plain` fake agents (`gated` is `plain` again, under the verification gate) |
| 3101 | `reconnect.spec.ts` only: a TCP forwarder in front of the app that cuts the connect stream |

Continued: [system-tests-2](system-tests-2.md).
