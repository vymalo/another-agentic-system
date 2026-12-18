# Signed requests: the claim object

Part of [signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

The claim object of `cratestack-cose`: a tagged `COSE_Sign1` with CWT claims in the protected header and the [request binding](payload.md) as payload, verified by `cratestack_cose::open_claims`. The format is that crate's, byte for byte (verified at `v0.17.2`, [tests](kept-true.md)); the orchestrator writes it with `sign_claims`.

```text
COSE_Sign1 = #6.18([
  protected   : bstr .cbor {                 ; signed, exactly these entries, in this order
      1  => -19,                             ; alg: Ed25519 (RFC 9864), nothing else
      4  => bstr .size 8,                    ; kid: the issuer
      15 => {                                ; CWT claims (RFC 9597), labels ascending
          3 => tstr,                         ;   aud
          4 => uint,                         ;   exp
          6 => uint,                         ;   iat
          7 => bstr .size 16,                ;   cti
      },
      16 => "application/vnd.vymalo.tool-request.v1+cwt",   ; typ (RFC 9596): the domain separator
  },
  unprotected : {},                          ; always empty
  payload     : bstr,                        ; the request binding (JSON)
  signature   : bstr .size 64,               ; Ed25519 over the Sig_structure
])
```

The signature is over the `Sig_structure` of [RFC 9052 §4.4](https://www.rfc-editor.org/rfc/rfc9052#section-4.4) with `external_aad` empty: `["Signature1", protected, h'', payload]`, deterministic CBOR (RFC 8949 §4.2.1).

[The claims](claims.md).
