# Prompt statement (v1): what the orchestrator checks

Part of [A2A extension: prompt statement (v1)](../prompt-statement-v1.md).

| Case | Answer |
|---|---|
| The live card does not list the exact URI | Plain A2A message: no metadata, no activation |
| No envelope, or the binding cannot be computed | The same |
| A client that is not a signing client sends an envelope that is not the request's | The envelope is dropped; the message is served without it |
| The binding is over 1 KiB | `400`, nothing written |
| A signing client's envelope is missing, or not a `COSE_Sign1` of the profile | `403 prompt_signature_invalid`, nothing written ([ADR 0087](../../architecture/09-architecture-decisions.md), decision 7) |
| The envelope's `p` is not the hash of the request as received | `403 prompt_signature_invalid` |
| `iat` more than 300 s old | `403 prompt_signature_expired` |
| `iat` more than 60 s ahead of the clock | `403 prompt_signature_invalid` |

The orchestrator never reads the envelope's signature or certificate: that is the gateway verifier's job.

**The size limit is unsettled.** The orchestrator accepts an envelope up to **16 KiB** (`orch_prompt_envelope::MAX_ENVELOPE_LEN`), adam's limit is **8 KiB**. One between the two passes intake and then makes adam refuse the message. Until one number is chosen, keep envelopes under **8 KiB**.
