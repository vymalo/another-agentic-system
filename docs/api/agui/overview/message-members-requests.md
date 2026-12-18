# What a run carries: mentions, parts, tier

| Member | Meaning | Page |
|---|---|---|
| `forwardedProps["vymalo.mentions"]` ([ADR 0026](../../../architecture/09-architecture-decisions.md), [`mentions-v1.md`](../../mentions-v1.md)) | checked before anything is written (400, 422, 503), recorded as `user_message.mentions`, shown as `metadata["vymalo.mentions"]` on the `TEXT_MESSAGE_START` | [mentions](../forks/mentions.md#mentions) |
| `forwardedProps["vymalo.parts"]` ([ADR 0128](../../../architecture/09-architecture-decisions.md), [`message-parts-v1.md`](../../message-parts-v1.md)) | data and the ids of uploaded files; shown in `metadata["vymalo.parts"]`. The setting `chat.parts` is on by default; when `false`, a run that names a part is `422 parts_unavailable`. An agent that takes files lists `vymalo.inputModes` in its capabilities | |
| `forwardedProps["vymalo.tier"]` ([ADR 0061](../../../architecture/09-architecture-decisions.md), [`access-tier-v1.md`](../../access-tier-v1.md)) | checked before anything is written; shown on `TEXT_MESSAGE_START.metadata["vymalo.tier"]`; the capabilities document's `custom[<access-tier/v1 URI>] = {tiers, default, maxTier?}`. The agent side is adam-rs's | [access tier](../forks/mentions-3.md#access-tier) |
