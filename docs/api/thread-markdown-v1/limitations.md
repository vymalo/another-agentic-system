# Thread as Markdown: limitations

Part of [thread as Markdown (v1)](../thread-markdown-v1.md).

- **A share link has no export.** A reader of a link ([ADR 0040](../../architecture/09-architecture-decisions.md)) gets the AG-UI stream and history, not `ThreadExport`, and the Markdown is defined over the export. So Export Markdown is not offered on a shared link. A reader-side export would need its own route with the share's privacy rules (no step input or output, no owner).
- **Other versions of an edited message are not reachable from the export.** They are in `listThreadBranches`, a second call the mapping does not make.
- **No display name of the person.** The log's person is an e-mail address. The file says `*Person*`, never the address, and cannot say who a shared reader is.
