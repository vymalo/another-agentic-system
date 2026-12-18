# Agent mode: conformance, verified and unverified

Part of [A2A extension: agent mode (v1)](../agent-mode-v1.md).

## Conformance

*Unbuilt:* `dev/mode-real-e2e.sh`, in `dev/e2e-all.sh`. The real `chat` (a folder with two modes) gets a message with the second mode, and its model request in `mock-model`'s journal carries that mode's instructions. An unlisted mode is `422` and "nothing sent" holds on both journals. First a `bump-adam` (the coder pin predates `2c2b551d`), and `dev/agents/chat/agent/` needs a `modes/` folder with two modes narrowing by `tools:` only.

Mock-agent checks, each red before its fix: the mode arrives in the metadata with the URI activated; an unlisted mode is `422` and writes nothing; no pick sends no member and activates nothing; the message's mode beats the thread's; an unpicked message keeps the task's mode; a redelivery carries the recorded mode; a rework carries the job's last mode.

## Verified and unverified

- *Verified 2026-11-27* (adam-rs `e8809b4d`, ADR 0039 answer 3 and its amendment): the URI, the card `params`, `metadata[URI] = {"mode": name}`, an unknown mode is `InvalidParams` `mode_not_offered`, the tier caps every mode, a mode file's `permission:` is refused at load, no echo. The coder's card lists `build` (default) and `plan`; the hold rule and `CONTEXT_MODE` are in `crates/adam-a2a-runtime/README.md`.
- *Unverified:* that the coder image this stack pins serves it; the names `vymalo.mode`, `mode` on the thread and the capabilities shape are this system's.
