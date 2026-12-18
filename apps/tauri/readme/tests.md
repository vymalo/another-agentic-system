# Tests

Part of [Desktop app](../README.md).

`cargo test --locked` in `src-tauri`: the shells' mapping (`assets.rs`: a thread, its data and its segment files to `/threads/_`, a share link to
`/s/_`, everything else itself), and the listener's (`loopback.rs`: only a `GET /callback` is the callback; only an address of the build's issuer is
opened, never another host, port or scheme; a silent, closed or other connection does not hold up the callback; the first of two futures wins, as
a cancel does). The page's side is `web/src/lib/auth/desktop.test.ts` (the loopback redirect, the code exchanged with a proof, the page loaded again or
kept, the issuer's `access_denied` and a state the page did not make each storing nothing and exchanging nothing, signing out in the browser) and
`web/src/features/session/components/sign-in-screen.dom.test.tsx` (Cancel while the browser is open, and no error after it).

Continued: [tests-2](tests-2.md).
