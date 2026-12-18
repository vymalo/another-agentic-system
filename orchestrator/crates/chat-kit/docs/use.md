# The 402, broken homes, consuming

## The 402 capability

The 402 is the application's rule, not the orchestrator's. A home with an application-level limit reports `LimitRule::Enforced` and is held to the event. Examples: a BFF in front of the HTTP API, or an embed home with an `Admission`. The orchestrator's HTTP API has no such limit. So its home reports `NotApplicable`. Its own over-quota refusal is `403 allowance_spent`. `vymalo.limit_reached` is the application's ([`agui.md`](../../../../docs/api/agui.md)). That is a capability of the home, not a gap in the kit.

## Deliberately broken homes

`double::RepeatedReplay` repeats the frame at the cursor and `double::GappedReplay` drops the first frame after it. The kit's own tests run the replay case against both and require a failure, so the case is proven to fail a broken home.

## Consuming it

```toml
[dev-dependencies]
orch-chat-kit = { git = "https://github.com/vymalo/another-agentic-system", rev = "<sha>", package = "orch-chat-kit" }
tokio = { version = "1", features = ["macros", "rt"] }
```

Inside this workspace, `orch-chat-kit = { workspace = true }`.
