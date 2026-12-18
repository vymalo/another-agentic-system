# Every key: artifacts

The artifact store ([ADR 0032](../../../architecture/09-architecture-decisions.md)). Absent: no store, and a file an agent hands over is refused with "no artifact store configured". Present: `store` is required.

| Key | Type, default |
|---|---|
| `artifacts.store` | `fs` \| `s3`; required with the section. Names only what this build compiled in (`fs` needs the Cargo feature `artifacts-fs`, `s3` needs `artifacts-s3`, else exit 78 naming it). The chosen store's section is required and the other's is an error |
| `artifacts.fs.root` | path relative to this file's directory; required with `store: fs`. Made (mode `0700`) when missing. Every role must see the same directory (one machine or a shared volume) |
