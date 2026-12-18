# Signed turns (v1): the rows

Part of [A2A extension: signed turns (v1)](../signed-turns-v1.md). The task's agent message carries `metadata[URI]`. Members beyond adam's own (`run`, `cnv`, `idx`, `prv`, the rows) are **proposals to put to adam for T4**:

```json
{"run": "<task id>", "cnv": "<base64url sha-256 of the conversation id>", "idx": 12, "prv": "<chain hash before idx 12>",
 "statement": "<adam-turns/v1 detached JWS over {run, cnv, len, chain}>", "source": "<source context id, on a fork>",
 "rows": [{"role": "assistant", "content": "...", "extra_content": {"adam": {"turn_signature": "<header>..<signature>"}}},
          {"role": "tool", "content": "...", "extra_content": {"adam": {"turn_signature": "<header>..<signature>"}}}]}
```

The form of a row is on [its page](form.md); what the shape requires of adam is on [its page](asks.md).
