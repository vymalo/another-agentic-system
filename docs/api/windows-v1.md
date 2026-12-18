# Windows (v1)

A **window** is a view onto something a run produces, such as a page it serves or an app it builds. A person can watch it and an agent can drive it.

[ADR 0092](../architecture/09-architecture-decisions.md). **Proposed.** Built: the port, a fake adapter and the four tools on it (slice 3). No real adapter exists.

## Constants

| Name | Value | Why |
|---|---|---|
| `MAX_FRAME_BYTES` | 2 MiB | A larger frame is refused, not scaled |
| `MAX_WINDOWS_PER_THREAD` | 4 | A person watches a page or two |
| `MAX_ACTIONS_PER_CALL` | 8 | A `window_act` is a short script |
| `WINDOW_TTL_SECS` | 900 | A window left alone closes itself |
| `MAX_URL_BYTES` | 2048 | The URL a `window_open` may name |

## The port

The port lives **on the server side of the run** (ADR 0092 decision 1). Its four calls are the whole surface:

| Call | Input | Answer |
|---|---|---|
| `open` | a URL, or a page the run serves | a window id, and the first frame |
| `look` | a window id | one frame (a screenshot, not a stream) |
| `act` | a window id and up to `MAX_ACTIONS_PER_CALL` actions | the frame after the actions |
| `close` | a window id | nothing; idempotent |

An action is `click {x, y}`, `type {text}`, `scroll {dy}` or `key {name}`. A window's **state is the run's**: closing the client does not close the window, and a client that returns reads the current frame.

## More

- [The tools and a frame](windows-v1/tools.md)
- [The client side, errors and limits](windows-v1/client.md)
- [What slice 3 built, and what it did not](windows-v1/built.md), [and logging](windows-v1/logging.md)
