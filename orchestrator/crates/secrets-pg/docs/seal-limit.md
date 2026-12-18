# How many seals one key may make

With random 96-bit nonces, NIST SP 800-38D section 8.3 allows at most 2^32 invocations under one key (verified 2026-10-14). Every `put`, `rotate` and `rewrap` of a row is a seal. At 100 000 a day that is 118 years; at ten million a day, 430 days. Rotate before a deployment nears it.
