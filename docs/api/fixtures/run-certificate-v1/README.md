# Run-certificate contract v1: wire fixtures

The bodies of `POST /internal/runs/{run}/certificate`, served by the credential broker on its internal listener ([ADR 0101](../../../architecture/09-architecture-decisions.md)). Adam's issuer tests and the broker's route tests both read these files, so the shape cannot drift.

The route has no edge route. The caller presents a projected service-account token for the broker's audience, once per run.

## The request: `request.v1.json`

```json
{"v": 1, "csr": "<base64 DER of a PKCS#10 CSR>"}
```

- `v` is the contract version, in the body. A later shape adds a version, not a second route.
- `csr` is a base64 (standard, padded) PKCS#10 request with an **Ed25519** key. Adam makes the key and the CSR inside the run, and the private key never leaves it.
- The broker ignores the CSR's subject and extensions.

## The answer: `answer.v1.json`

```json
{"v": 1, "chain": ["<base64 DER>", "<base64 DER>", …]}
```

- `chain` is the leaf first, then its intermediates, at most 8. The root is omitted.
- There is no `kid` or `notAfter`: read both from the leaf.
- The leaf has one critical URI SAN, `urn:another:person:<sub>:agent:<run>`. Its extended key usage is client authentication and its key usage is `digitalSignature`. It signs model requests only.

The refusals are on [their own page](refusals.md); the [fixture chain](fixture-chain.md) says how the certificates were made.
