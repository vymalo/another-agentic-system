# Signed tool requests (v1): the claim object

Part of [Signed requests to a tool server (v1)](../signed-tool-requests-v1.md); the header is on [its page](header.md).

It is `cratestack-cose`'s claim object, byte for byte (*verified 2026-11-02*, v0.17.2). It is a `COSE_Sign1` whose protected header carries the CWT claims and whose payload is the [request binding](payload.md). The orchestrator writes it with `sign_claims`; `open_claims` verifies it.

```text
COSE_Sign1 = #6.18([
  protected : bstr .cbor {       ; signed, exactly these entries, in this order
    1  => -19,                   ; alg: Ed25519 (RFC 9864), nothing else
    4  => bstr .size 8,          ; kid: the issuer
    15 => { 3 => tstr,           ; aud
            4 => uint,           ; exp
            6 => uint,           ; iat
            7 => bstr .size 16 },; cti
    16 => "application/vnd.vymalo.tool-request.v1+cwt"},  ; typ (RFC 9596)
  unprotected : {},              ; always empty
  payload : bstr,                ; the request binding (JSON)
  signature : bstr .size 64])    ; Ed25519 over the Sig_structure
```

The signature covers the `Sig_structure` of [RFC 9052 §4.4](https://www.rfc-editor.org/rfc/rfc9052#section-4.4) with empty `external_aad`: `["Signature1", protected, h'', payload]`, deterministic CBOR (RFC 8949 §4.2.1). Ed25519 is deterministic, so equal inputs give equal bytes.
