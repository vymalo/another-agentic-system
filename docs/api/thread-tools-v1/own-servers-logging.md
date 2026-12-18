# Thread tools: the rmcp library and logs

Part of [what a person's server says](own-servers-redaction.md).

The `rmcp` library logs what it receives (the server's `instructions` at `info`, every message at `debug` and `trace`) and the URL of a failed request (`warn`, `error`), not the relay's to scrub. So the orchestrator switches it off. `rmcp=off` is the default filter and is added to a `RUST_LOG` that does not name `rmcp` (the chart's `RUST_LOG=info` runs as `info,rmcp=off`), and the person's-server client also takes the URL and the server's body out of its errors. An operator naming `rmcp` (`RUST_LOG=info,rmcp=info`) gets the library's lines and with them what a stranger's server said, the lent bearer included if it chose to say it back.
