# Signing in, continued

Part of [Signing in](signing-in.md).

Once signed in, the page loads itself again where it was, as a browser's page does after the callback (what asked for a session before there was
one waits for that load); a sign-in from the banner of a session that ended keeps the page, as the browser's popup does. While the browser is open, the sign-in screen says so and has **Cancel** (`loopback_cancel`): the listener closes and the page is as before, with no
error, so an abandoned browser tab does not hold the button for five minutes. The page keeps what it keeps in a browser: a non-extractable DPoP key and the tokens in IndexedDB, in the webview's own profile. The app's
process makes no request to the issuer and never sees a token; it only listens on the loopback address for one `GET /callback`, which it
refuses for any other path or method (a connection that sends nothing for 5 seconds, fails or asks for something else is dropped and the listener
goes on), and opens in the browser only an address of the issuer's origin it was built with. The `state` and PKCE stop a forged
callback from another local process. Signing out revokes the refresh token from the page and opens the issuer's end-session page in the browser,
never in the app. Why the webview's IndexedDB and not the OS keychain: [ADR 0047, Amendment (2026-10-09): the desktop app](../../../docs/architecture/09-architecture-decisions.md).

