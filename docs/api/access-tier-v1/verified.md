# Access tier: verified and unverified

Part of [access tier (v1)](../access-tier-v1.md).

**Verified against the A2A specification** ([`steps-v1.md`](../steps-v1/checked-against.md)): extensions are card objects with `uri`, `description`, `required`, optional `params`. A client activates one with the `A2A-Extensions` header; `Message.extensions` lists the URIs on a message. Extension data goes in `metadata`. A `SendStreamingMessage` stream that returns a task must begin with it ([`steer-v1.md`](../steer-v1.md#verified-and-unverified-2026-10-02)), so the first event carries the echo.

**Verified here:** adam-rs at `8847c28` ([ADR 0014](../../architecture/09-architecture-decisions.md)) has `merge_pull_request`, `rename_repository` and `delete_repository` under its gates (`bin/adam-coder/src/tools/admin.rs`). Its card lists the extension, `create_repository` asks unless the tier is `bypass`, and the vendored GitHub tools stay read-only.

**Unverified:**

- Which A2A error an agent answers for an unhonoured tier.
- Whether kagent rejects an unknown metadata key. Nothing is sent to a card without the URI.
- The scenario against the real coder, `dev/tier-real-e2e.sh`. Its first run is CI's `Coder E2E`.
