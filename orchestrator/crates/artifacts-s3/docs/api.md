# API at a glance

| Item | What |
|---|---|
| `S3Artifacts::new(S3Config) -> Result<_, BuildError>` | builds the store without connecting (a control plane starts without waiting for the bucket; the first call finds an unreachable one). Installs the `rustls` provider if none. Cheap to clone |
| `S3Config::new(bucket)` | `.with_region(r)` (default `us-east-1`); `.with_endpoint(url)` (a server other than AWS: the bucket is in the path, `<endpoint>/<bucket>/<key>`; `http://` allowed); `.with_public_endpoint(url)` (the host of every presigned URL, as agents reach the bucket; without it nothing is presigned); `.with_prefix(p)` (keys under `p/`); `.with_credentials(access_key_id, secret_access_key)` (`SecretString`s, **required**); `.with_timeout(d)` (one request, 60 s). `Debug` shows `<redacted>` |
| `BuildError::Config(text)` | no credentials, or a configuration the library refuses; the text never holds a credential |

Next: [`impl ArtifactStore for S3Artifacts`](store.md).
