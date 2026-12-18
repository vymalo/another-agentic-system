# Intake

## The signed prompt

A signing client's run reads the `Prompt-User-Signature` header and checks it with [`orch-prompt-envelope`](../../prompt-envelope/README.md). `p` recomputed from the request as it arrived (JSON or CBOR), the `iat` window, `403 prompt_signature_invalid` or `prompt_signature_expired`.

The binding is recomputed for every client that sends an envelope, listed or not. An envelope that is not the request's, or whose binding cannot be computed, is refused from a listed client and dropped from any other. So the agent is never sent an envelope without its binding. A binding over 1 KiB (an unknown `resume` interrupt id can make one) is a `400` before anything is written. Test. `tests/prompt_signature.rs`.

Next: [The parts of a message (ADR 0128)](parts.md).
