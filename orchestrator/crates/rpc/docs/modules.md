# The chat schema as six modules

A CrateStack schema generates one dispatcher whose stack frame grows with its procedures. `chat.cstack` is therefore served as six schemas, each with its own router (ADR 0125, amended 2026-12-19).

| Module | Procedures |
|---|---|
| `conversation` | threads, AG-UI, prompts, approvals, comments, answer reports |
| `collab` | teams, sharing, files, devices, limit profiles |
| `agents` | agents, tool servers, cloud agents, schedules |
| `identity` | the caller, account, sign-up, blocks, API keys, links, memories, model keys |
| `projects` | shared projects: people, chats, agents, the pledge |
| `files` | all the files a person uploaded |

`chat.cstack` stays the whole API. The web client and `orch-sdk` generate from it, so their paths and types do not change.

## The front router

`src/front.rs` serves `/rpc/...` and hands each call to its module, by the op's row in the module's table (`Module::of_op`). A name no table holds goes to `identity`, which answers CrateStack's own 404.

`POST /rpc/batch` holds the operations of one module. A batch of two is refused with `400` before any frame runs. A frame with an unknown op does not count: its module answers it with an error frame.

## The module files

A part is locked to its root, so the modules cannot share the parts of `chat.cstack`. `schema/modules/` holds copies, written by `tests/schema_modules.rs`. `chat.cstack` and its parts do not change. A type that parts of two modules use is taken out of the copies into `schema/modules/common.cstack`, which each module imports.

After a change to `chat.cstack` or its parts, run `ORCH_UPDATE_SCHEMA_MODULES=1 cargo test -p orch-rpc --test schema_modules` and commit the files. The same test checks that the modules add up to `chat.cstack`, procedure by procedure and digest by digest.

A module has at most 40 procedures. To add a part, list it in the test and in `registry.rs`.
