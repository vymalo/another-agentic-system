# Signed requests: security notes

Part of [signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

- **It gives:**
  - authenticity of the orchestrator, by a key only it holds.
  - integrity of this request (method, path, body).
  - the person and conversation as the orchestrator asserts them.
  - a bounded replay window, single use when the server records the `cti`.

  It is not encryption. The transport is `https`, and only a development stack uses anything else.
- **It does not give** a true owner identity. The orchestrator authenticated the person ([ADR 0033](../../architecture/09-architecture-decisions.md)) and the server trusts its key to say so. A leaked key lets its holder name any owner on that server while the key is pinned. So:
  - scope one key to one server, keep it by reference in a secret store, and rotate it.
  - apply the server's own owner policy as strictly as for the person.
- **No bearer, no shared secret.** There is nothing to copy from the orchestrator's logs and replay after a minute. A server holds nothing that lets it speak as the orchestrator to another, because it pins a public key.
- **Untrusted answers.** What the server answers is untrusted text ([`thread-tools-v1.md`](../thread-tools-v1.md)).
- **Out of scope.** The static bearer of A2A agents and the HMAC thread-tools token are unchanged, as is who may reach which orchestrator route ([ADR 0080](../../architecture/09-architecture-decisions.md), "What is not decided here").
