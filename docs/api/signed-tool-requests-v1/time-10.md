# Signed requests to a tool server (v1): Time, part 10

Part 10 of [Signed requests to a tool server (v1): Time](time.md).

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
```

Next: [part 11](time-11.md).
