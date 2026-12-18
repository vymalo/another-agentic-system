# Every key: artifacts, S3 store

| Key | Type, default |
|---|---|
| `artifacts.s3.bucket` | 3 to 63 characters of `a-z`, `0-9`, `-`, `.`, starting and ending with a letter or digit; required with `store: s3`; the bucket must exist |
| `artifacts.s3.region` | slug, `us-east-1` |
| `artifacts.s3.endpoint` | `http(s)` URL with a host, no credentials, query or fragment; absent: AWS S3. The bucket is then in the path (`<endpoint>/<bucket>/<key>`). An `http` endpoint sends files in the clear |
| `artifacts.s3.prefix` | `a-z A-Z 0-9 . _ - /`, no `..`, at most 128 characters; keys go under it, so one bucket serves several deployments |
| `artifacts.s3.accessKeyId`, `artifacts.s3.secretAccessKey` | **secrets**, required with `store: s3`. Static credentials only: no `AWS_*` variables or instance profile |
| `artifacts.s3.timeoutSecs` | 1 to 3600, `60` (one request) |
