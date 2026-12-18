# Model pick (v1): storage and conformance

Part of [A2A extension: model pick (v1)](../model-pick-v1.md).

## Stored

The `user_message` holds the resolved pick as `pick: {model?, reasoningEffort?}`, omitted when none, an axis omitted when not named. The thread row holds its default (`threads.pick`, one column per store, no event). Redelivery, a fork's first message (`model`, `reasoningEffort` on the fork body) and an edit that names none carry it. The projection shows nothing of it: the chips are the composer's (`web/src/features/pick`). A thread's default is **not** copied into a fork or an export.
