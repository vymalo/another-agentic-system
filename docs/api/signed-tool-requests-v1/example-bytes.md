# Signed requests: the worked example, byte by byte

Part of [the worked example](example.md).

The `COSE_Sign1`, 379 bytes, taken apart:

```text
d2                                       tag 18 (COSE_Sign1)
84                                       array of 4
  58 76                                  protected: bstr of 118 bytes
    a4                                   map of 4
      01 32                              1 (alg): -19 (Ed25519)
      04 48 34b84aeaf4b08543             4 (kid): 8 bytes
      0f a4                              15 (CWT claims): map of 4
        03 78 19 68747470733a2f2f746f6f6c732e6578616d706c652f6d6370
                                         3 (aud): "https://tools.example/mcp"
        04 1a 6ab13b9e                   4 (exp): 1790000030
        06 1a 6ab13b80                   6 (iat): 1790000000
        07 50 0102030405060708090a0b0c0d0e0f10
                                         7 (cti): 16 bytes
      10 78 2a 6170706c69636174696f6e2f766e642e76796d616c6f2e746f6f6c2d726571756573742e76312b637774
                                         16 (typ): "application/vnd.vymalo.tool-request.v1+cwt"
  a0                                     unprotected: {}
  58 bc <the 188 payload bytes>          payload
  58 40 52cbf9697976fd425106240e9a43b84d6f0234abb2fc03ea0d482550f468b09c27f3e87381cf5ddde735f40f89c67d685b67682ee15efb99b74d3cc46ffc5b00
                                         signature: 64 bytes
```

[The header value](example-header.md).
