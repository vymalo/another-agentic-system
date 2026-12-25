# Steps: the files a run changed and the sources of an answer

An agent may send two artifacts beside its steps. With them, the steps view can say what the run changed and what an answer rests on. Each is an ordinary A2A artifact with a data part, read by name, as `branch` and `checks` are. The orchestrator logs it as an `artifact` event and says it as a `vymalo.artifact` activity with a `kind` ([typed artifacts](../agui/steps/typed-artifacts.md)). The gate has no opinion on either.

**Status:** built in the orchestrator, and in Adam since 2026-12-25 ([adam#1093](https://github.com/vymalo/another-adam-rs/pull/1093)). The Adam that this repository pins is older, so nothing arrives before the pin moves. Adam's coder sends `files_changed` after each push; an agent whose tools name web pages sends `sources` to a client that activated `steps/v1`.

## `files_changed`

```json
{"files": [{"path": "src/main.rs", "status": "modified", "added": 12, "removed": 3},
           {"path": "b.rs", "status": "renamed", "from": "a.rs"}],
 "more": 4}
```

| Member | Rule |
|---|---|
| `files` | A list. Read in order; at most 200 are kept, and the others are counted in `more`. |
| `path` | Required: text of 1 to 1024 bytes with no control character. An entry without a usable `path` is left out. |
| `status` | `added`, `modified`, `deleted` or `renamed`. Anything else is dropped and the entry stays. |
| `added`, `removed` | Whole numbers of lines, 0 or more. Anything else is dropped and the entry stays. |
| `from` | For a rename, the old path, under the rule of `path`. |
| `more` | The files the run changed that the list leaves out. The activity adds to it the files the cut left out. |

One `files_changed` artifact is the whole list for the run, as the agent last said it: a client shows the newest. An artifact with no usable entry is an ordinary file.

## `sources`

```json
{"messageId": "msg-7", "sources": [{"url": "https://example.com/a", "title": "A page", "snippet": "the words"}]}
```

| Member | Rule |
|---|---|
| `messageId` | Required: the id the agent gave the answer (the `messageId` of its message), of 1 to 128 bytes. |
| `sources` | A list of at most 20. An entry without an `https` link is left out: no user information, no space, control character or backslash, at most 2 KiB. |
| `title`, `snippet` | Text, trimmed, cut at 300 and 500 bytes. |

A client lists the sources under the message with that id. An answer said again under a derived id (`<id>~<seq>`) keeps the agent's id here. Every word is the agent's: show it as plain text, and open a link only when the person asks.

## `canWrite` on an ask

The `vymalo.ask` activity of an asked agent (a sub-agent run) adds `canWrite: false` when the person's role holds that agent to the `plan` tier. It is absent otherwise, and absent means `true`. It tells what the role allows the agent, so a client can mark a run as read-only; it does not say what the agent did.
