# Signing in

Part of [Desktop app](../README.md).

```mermaid
sequenceDiagram
  participant P as Page (webview)
  participant A as App (Rust)
  participant B as System browser
  participant K as Keycloak
  participant O as Orchestrator
  P->>A: loopback_listen
  A-->>P: a port on 127.0.0.1
  P->>P: PKCE verifier, state, redirect http://127.0.0.1:port/callback (kept in IndexedDB)
  P->>A: loopback_sign_in(authorization URL)
  A->>B: open the URL
  B->>K: sign in
  K-->>B: redirect to 127.0.0.1:port/callback with code and state
  B->>A: GET /callback
  A-->>B: "You can go back to the app"
  A-->>P: the callback address
  P->>K: token request with the code, the verifier and a DPoP proof (CORS: tauri://localhost)
  K-->>P: access and offline refresh tokens bound to the page's key
  P->>P: loads again at the page it was on
  P->>O: DPoP requests to the API's origin (CORS)
```

```mermaid
stateDiagram-v2
  [*] --> signed_out
  signed_out --> listening: Sign in (loopback_listen)
  listening --> in_browser: loopback_sign_in opens the browser
  in_browser --> signed_in: callback, state checked, code exchanged
  in_browser --> signed_out: refused, abandoned (5 minutes) or a state the page did not make
  signed_in --> signed_in: refresh (rotated), once, under a Web Lock
  signed_in --> signed_out: Sign out (revoked; the issuer's page opens in the browser)
```

Continued: [signing-in-2](signing-in-2.md).
