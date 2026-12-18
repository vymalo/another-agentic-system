# The wire: words

| Word | Meaning |
|---|---|
| **compact signed wire** | Request type `application/vnd.another.cose+cbor-seq; v=1`. A body up to 4 KiB is one `COSE_Sign1` message. A larger one is a signed head, then signed, chained chunks. The codec is the public `adam-cose-stream` crate. |
| **inner type** | The type inside the signature, always CBOR: `application/cbor` or CrateStack's `application/vnd.cratestack.compact+cbor`. |
| **plain CBOR** | The same types, unsigned. A first-party client with no signing key sends this. |
| **answer form** | An answer in the compact type whose item 0 is unsigned and names the inner type, then the answer's items. |
| **standards-bound endpoint** | One whose shape a standard fixes for every client: probes, metrics, discovery documents, OAuth and OpenID Connect, third-party webhooks, raw file bytes. |
| **file key** | A stored file's name: `threads/<thread>/<sha256>` (artifact) or `file-<thread>-<sha256>` (a person's file). Never a URL. |
