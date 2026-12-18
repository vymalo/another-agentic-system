# The upload id

`UploadClaims { thread, job, sha256, size, media_type, expires_at }`, `mint_upload_id(&keys, &claims)`, `verify_upload_id(&keys, id)`: the upload id of [`uploads/v1`](../../../../docs/api/uploads-v1.md), what `request_upload` issues and the dispatcher reads back with no table.

```text
<kid>.<base64url(payload)>.<base64url(MAC)>
payload {t, j, h, s, m, e}   thread, job, hash in hex, size, type, expiry in whole seconds (in clear)
MAC     HMAC-SHA-256 under the token's key over "uploads/v1\n<kid>.<payload>"
```

- The domain line means a token's signature is never an id's, and the id's first segment is a `kid`, not a header, so an id is never a token.
- `kid` picks the current or previous key, as for a token. At most `MAX_UPLOAD_ID_BYTES` (1024).
- `verify_upload_id` does not look at the time: whether the URL had expired when the object arrived is the caller's, from `expires_at` and the object's time.
- `UploadIdError` names the first failing check; none shows a byte of the id or a key.
