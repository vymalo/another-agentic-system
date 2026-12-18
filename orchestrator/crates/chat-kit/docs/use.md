# The 402, broken homes, consuming

## The 402 capability

The 402 is the application's rule, not the orchestrator's. A home with an application-level limit (a BFF in front of the HTTP API, or an embed home with an `Admission`) reports `LimitRule::Enforced` and is held to the event. The orchestrator's HTTP API has no such limit, so its home reports `NotApplicable`: its own over-quota refusal is `403 allowance_spent`, and `vymalo.limit_reached` is the application's ([`agui.md`](../../../../docs/api/agui.md)). That is a capability of the home, not a gap in the kit.

## Deliberately broken homes

`double::RepeatedReplay` repeats the frame at the cursor and `double::GappedReplay` drops the first frame after it. The kit's own tests run the replay case against both and require a failure, so the case is proven to fail a broken home.

## Consuming it

```toml
[dev-dependencies]
orch-chat-kit = { git = "https://github.com/vymalo/another-agentic-system", rev = "<sha>", package = "orch-chat-kit" }
tokio = { version = "1", features = ["macros", "rt"] }
```

Inside this workspace, `orch-chat-kit = { workspace = true }`.
