# CI

The `embed` job of `.github/workflows/orchestrator.yml` runs both examples, `cargo fmt --check`, `cargo clippy -p orch-embed --all-targets -- -D warnings` and `cargo test -p orch-embed`. It fails if the normal dependency tree holds `axum`, `sqlx`, `tokio-postgres` or `hyper` (ADR 0076 decision 4).

The `embed-targets` job builds a release staticlib of `orch-embed` and `orch-agent-adam` (only `embedded`) for `aarch64-apple-ios`, `aarch64-linux-android`, `aarch64-apple-darwin` and `x86_64-unknown-linux-gnu` and reports sizes in its log. The size is a ceiling: the application's link strips it. Run `cargo xtask ci embed-targets <target>` on a matching host; Android needs `ANDROID_NDK_HOME`.
