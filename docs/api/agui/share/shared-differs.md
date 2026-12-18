# Shared threads: the reader projection

The log goes through the reader projection (`orch_app::reader`):

- A person's messages are by **"the owner"**, never an e-mail.
- `thread_forked`, `ui_catalog`, `thread_shared` and `thread_unshared` become an inert event with the same `seq` (numbering and a client's cursor hold; the projection says nothing for it).
- A step has its label and state and, for a **public** reader, no input, output or detail unless `sharing.public.stepIo`. A file is not named to a public reader unless `sharing.public.files`. `agent_reasoning` follows `stepIo` too.
- The `href` of a kept file names **the link's own route**, not the owner's `/api/threads/{id}/artifacts/{sha256}`. That one is a 404 for someone with the link and not the thread. The link's route is `/api/shared/{token}/artifacts/{sha256}` signed in and `/api/public/shared/{token}/artifacts/{sha256}` public. History pages and their carry use it too (`orch_agui_projection::FileRoute`).
- A public reader is not shown where the agent's disk was. `/work/workspaces/<id>` reads `…` in an artifact's text, a check's and a rework's findings and a step's label. Free text is shown as the owner wrote it.
- Questions, approvals, hand-offs, checkpoints and team events are the owner's alone: a reader sees them inert.
