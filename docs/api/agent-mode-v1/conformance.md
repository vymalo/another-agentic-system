# Agent mode: conformance, verified and unverified

Part of [A2A extension: agent mode (v1)](../agent-mode-v1.md).

## Conformance

*Unbuilt:* `dev/mode-real-e2e.sh`, in `cargo xtask dev e2e-all`. The real `chat` (a folder with two modes) gets a message with the second mode. Its model request in `mock-model`'s journal carries that mode's instructions. An unlisted mode is `422`, and "nothing sent" holds on both journals. First a `bump-adam` (the coder pin predates `2c2b551d`). `dev/agents/chat/agent/` needs a `modes/` folder with two modes narrowing by `tools:` only.

Mock-agent checks, each red before its fix:

- The mode arrives in the metadata with the URI activated.
- An unlisted mode is `422` and writes nothing.
- No pick sends no member and activates nothing.
- The message's mode beats the thread's.
- An unpicked message keeps the task's mode.
- A redelivery carries the recorded mode, and a rework the job's last mode.

## Verified and unverified

- *Verified 2026-11-27* (adam-rs `e8809b4d`, ADR 0039 answer 3 and its amendment): the URI, the card `params` and `metadata[URI] = {"mode": name}`. An unknown mode is `InvalidParams` `mode_not_offered`. The tier caps every mode. A mode file's `permission:` is refused at load. No echo. The coder's card lists `build` (default) and `plan`; the hold rule and `CONTEXT_MODE` are in `crates/adam-a2a-runtime/README.md`.
- *Unverified:* that the coder image this stack pins serves it; the names `vymalo.mode`, `mode` on the thread and the capabilities shape are this system's.
