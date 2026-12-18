# Thread tools: the rmcp library and logs

Part of [what a person's server says](own-servers-redaction.md).

The `rmcp` library logs what it receives. The server's `instructions` go out at `info`, every message at `debug` and `trace`, and the URL of a failed request at `warn` and `error`. That is not the relay's to scrub, so the orchestrator switches the library off.

- `rmcp=off` is the default filter. It is added to a `RUST_LOG` that does not name `rmcp` (the chart's `RUST_LOG=info` runs as `info,rmcp=off`).
- The client of a person's servers also takes the URL and the server's body out of its errors.
- An operator naming `rmcp` (`RUST_LOG=info,rmcp=info`) gets the library's lines. With them comes what a stranger's server said, the lent bearer included if it chose to say it back.
