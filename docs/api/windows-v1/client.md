# Windows: the client side, errors and limits

## The client side

- **An image, sandboxed.** A frame is drawn as an image. Any interactive surface is a **separate origin** with `sandbox="allow-scripts"` and a CSP whose `connect-src` is `'none'` (ADR 0092 decision 7). It cannot reach the API or touch a credential. No `allow-same-origin`.
- **Closing is not losing.** The client re-reads the window when it returns (decision 6).
- **The capability is the deployment's.** `GET /api/config` says whether windows are served and which adapters exist. A client draws nothing where `windows` is absent.

## Errors, and which wins

Checked top to bottom, so a caller learns nothing about what a later row guards.

| Code | When |
|---|---|
| `windows_off` | The deployment serves no windows |
| `not_main_caller` | The caller is not the thread's `main` |
| `window_unknown` | `look`, `act` or `close` names a window this thread has not got, or an expired one |
| `url_refused` | `open`: a private, loopback or link-local URL the adapter cannot capture inside the run, one over `MAX_URL_BYTES`, or not `http(s)` |
| `too_many_windows` | `open` over `MAX_WINDOWS_PER_THREAD` |
| `invalid` | Actions outside the closed set or over `MAX_ACTIONS_PER_CALL`; a frame over `MAX_FRAME_BYTES` |

## Limitations

- **Not a remote desktop:** one window, one page, a short script.
- **Not live:** a frame is sampled (decision 3). A stream needs the platform's ingress path (decision 5b), which does not exist.
- **Not per-client:** two clients see the same window.
