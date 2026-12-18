# The digest of catalog 9, the version and the lock

**The digest of catalog 9** is `sha256:5f174ee91c50759d59a0d7e91e3a1dc2e7c110b82ee91d858f4a23a944ed72b2`, over a canonical form of 19,413 bytes (computed the same three ways). Taking `protocolVersion` out gives back catalog 8's digest, `sha256:22c333102bed676791dc9d47f21fc0a39be6e5062ef2c52f5a599ecca1b8341d`; a test can pin both.

To recompute a vector by hand:

```sh
printf '%s' '<the canonical form>' | sha256sum
python3 -c 'import json,hashlib,sys; c=json.dumps(json.load(sys.stdin),sort_keys=True,separators=(",",":"),ensure_ascii=False); print("sha256:"+hashlib.sha256(c.encode()).hexdigest())' < catalog.json
```

- `version` is an integer from 1, **bumped by hand on every change**. The newest catalog has the highest. **Version 9 is the first v2 catalog**; versions 1 to 8 are v1 documents and never v2 documents.
- The web keeps `catalog.lock.json`, `{"version": n, "digest": "sha256:…"}`, beside `catalog.json`. A test recomputes the digest and fails when the catalog changed without a new lock. It also fails when a lock has a new digest under the same version. So a version never names two catalogs. At the cutover the lock is `{"version": 9, "digest": "sha256:5f174ee91c50759d59a0d7e91e3a1dc2e7c110b82ee91d858f4a23a944ed72b2"}`.
