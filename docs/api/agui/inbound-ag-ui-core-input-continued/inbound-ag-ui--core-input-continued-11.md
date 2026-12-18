# AG-UI binding: Inbound: AG-UI → core input (continued) (11 of 15)

[All parts](../inbound-ag-ui-core-input-continued.md)

| `RunAgentInput` / request | Core effect |
|---|---|
|  header `Prompt-User-Signature` (ADR 0087, ADR 0120; the owner's decision of 2026-12-03) for the run's **new user message**, or the `resume` entry that carries an answer | The person's prompt envelope: an untagged `COSE_Sign1` `[protected, {}, p, signature]` as base64url without padding, at most 16 KiB; `protected` holds `{4: kid, 15: {6: iat, 7: nonce}}` (`kid` and `nonce` of 8 bytes), `p` is attached (32 bytes), the signature has 64 bytes. **The header is the only carrier**: |
