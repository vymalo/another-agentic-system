# Steps: the bounds and the redaction

Part of [the steps extension (v1)](../steps-v1.md).

[`StepReport::sanitize`](../../../orchestrator/crates/core/src/step.rs) applies these whatever the agent did.

| What | Bound |
|---|---|
| `input` | At most 4096 bytes serialized. Strings over 512 characters end in `…`. An `input` still over 4096 bytes becomes `{"_cut": true, "bytes": n}` (`n`: its size before the strings were cut). Below 12 levels it is `"…"`. An empty object is no input. |
| `output.text` | At most 8192 bytes. A longer text keeps its head (three quarters) and its tail, with a line `… n bytes not kept …` between, and `truncated` and `bytes` are set. An empty text is no output unless `error`. |
| a job | At most 2 MiB of `input` and `output.text` over all its steps. Past it a member is dropped and the step is logged with `ioDropped: true`. The step is always kept. |
| characters | Control characters except line break and tab are removed, in keys too. |

**Credentials.** Redaction runs before the cut. A value under a key ending in one of these becomes `"[redacted]"`:

`authorization`, `api_key`, `apikey`, `token`, `secret`, `password`, `passwd`, `private_key`, `cookie`, `credential(s)`, or `upload_id` ([`uploads/v1`](../uploads-v1.md)).

Text of these shapes is replaced by a marker:

- a bearer or basic credential, a JWT, a GitHub token, an `sk-` key, an AWS key id, a Slack token;
- a private key block, a password in a URL, a `password=` or `token=` pair;
- a presigned URL's `X-Amz-Signature=`, `X-Amz-Credential=` or `X-Amz-Security-Token=`;
- a JSON `"uploadId"`.
