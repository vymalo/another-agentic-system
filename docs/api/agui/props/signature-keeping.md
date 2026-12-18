# Prompt signature: order and keeping

- The check runs after the translation and before any write, and before the message rate limit and the allowance. The client-version refusal is in front of the whole API and comes first.
- The envelope and its **binding** (the CBOR preimage of `p`) are kept for the send path: the delegation's outbox row and the dispatcher's `SendRequest`. They reach the entry of [`prompt-statement/v1`](../../prompt-statement-v1.md) when the agent's live card lists it. The agent is never sent an envelope without its binding.
- A Stop & send that holds its message keeps both in the job ledger until the next job is delegated ([signed messages](../run/send-signed.md)).
- They are in no event, frame, step, export or log line. The export leaves them out.
- A client that is not listed, and a deployment that lists none, is never refused. The binding is recomputed for its envelope too: an envelope that is not the request's (or whose binding cannot be computed) is **dropped** and the message is served as one without it.
