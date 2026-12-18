# orch-window

The `Window` port (ADR 0092, [`windows-v1.md`](../../../docs/api/windows-v1.md)): a view onto something a run is producing. Slice 2: the port, its URL guard, a conformance testkit and a fake adapter; no network, no real adapter. Slice 3 serves it: `orch-surface-thread-tools`'s `WindowTools` (four tools over any `Window`), and the binary's feature `window-fake` mounts it on `FakeWindow`.

| Item | What |
|---|---|
| `Window` | `open`, `look`, `act`, `close`, each scoped to a `ThreadId` |
| `Action`, `Frame`, `WindowId`, `Opened` | the closed action set; a frame handed over by artifact reference |
| `WindowError` | `WindowsOff`, `NotMainCaller`, `WindowUnknown`, `UrlRefused`, `TooManyWindows`, `Invalid` |
| `check_url(url, resolved)` | the guard an adapter applies to the resolved addresses before connecting: refuses private, loopback, link-local, metadata, CGNAT, unique-local addresses and embedded-IPv4 forms (`orch_ports::is_public_address`), non-http(s), over-long URLs and a name resolving to nothing |
| constants | `MAX_FRAME_BYTES` 2 MiB, `MAX_WINDOWS_PER_THREAD` 4, `MAX_ACTIONS_PER_CALL` 8, `WINDOW_TTL_SECS` 900, `MAX_URL_BYTES` 2048 |

See: [Testkit](docs/testkit.md).
