# More tests

**`tests/cloud_agents.rs`** runs `cloud_agents_conformance!` against a stand-in with the owner's list, `Owner-Agent-Limit` and `409 owner-limit`. It checks the form (defaults kept, person's parts merged, no `audience`), the header only with a limit, the state mapping, another owner's id never asked. No person text in an error.

**`tests/mtls.rs`** runs certificate mode against a real TLS listener (`rustls`, a `WebPkiClientVerifier` over a root minted in the test). The listener sees the leaf and intermediate and no `Authorization`. A failing certificate source fails `ensure_ready` and the listener accepts zero connections. The same serial reuses its connection and a new serial opens one with the new leaf. Another authority's certificate is stopped. An expired one is not presented. The build refuses an `http` URL or unreadable CA.

The testkit can fail: `crates/ports/tests/provisioner_kit_catches.rs` builds fakes that each break one rule and asserts the matching case goes red.
