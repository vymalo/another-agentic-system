# Uploads: known gaps

Part of [what is left](left.md).

- A second slot for the same hash overwrites the object's `content-type` and file name (same bytes, same key, the later `PUT` wins). A fix is to short-circuit when `head(key)` finds an object, or a signed `if-none-match: *` once verified on RustFS.
- A transient store error in the ingest (`head`, `read_prefix`, `hash_object`) becomes a permanent refusal, because the update's idempotency key keeps the answer on redelivery. It should be retried when transient.
- The upload id is signed with the thread-tools key itself under a domain line, not a derived subkey (HKDF): compromising the key compromises both.
- `hash_object` is bounded by the request timeout (60 s), not by size: a store with no checksum makes the ingest read the object, and a large one may not be read in time.
- A refused upload can delete a file another delegation of the thread is keeping: between the inline `put` and the commit of its reference, the log does not hold it, so a refused slot for the same hash sees no user. It needs the same bytes sent inline and through a lying slot at once.
- Nothing signs `content-length`. A signer of our own might make the bucket enforce the size (unverified on S3 and RustFS); `object_store` 0.14.2 cannot.
