# Wire: what A2A allows

Part of [the wire (v1)](../wire-v1.md). Nothing here is built yet ([ADR 0130](../../architecture/09-architecture-decisions.md)).

Checked in the A2A specification at release 1.0.0 (`docs/specification.md` of `a2aproject/A2A`, commit `33e0c1a`).

| Section | What it says | What this design does |
|---|---|---|
| 12, 12.1 | An implementer MAY create a custom protocol binding. It MUST implement all core operations, keep the data model and its semantics, and document the binding. | The compact signed wire is a custom binding of A2A, not an extension. It carries every operation of `a2a.cstack`. |
| 12.2 | A binding MUST say how it encodes binary data. | A part's bytes are a CBOR byte string, never base64. |
| 5.8, 12.7 | A custom binding SHOULD be named by a URI in `supportedInterfaces[].protocolBinding`. A breaking change takes a new URI. | The card names it by a URI in place of today's `COMPACT-COSE`, and reads the old name for one release. |
| 12.3 | A binding MUST say how service parameters travel. | The extensions a call activates are the input's `extensions` member, as today. |
| 9, 11 | JSON-RPC uses `application/json`. HTTP+JSON SHOULD use `application/a2a+json`. | Both stay for third-party clients. |
| 4.6 | An extension adds data at the message and artifact extension points. Its URI holds a version. | Every extension rides inside the binding unchanged. No extension changes the wire. |
