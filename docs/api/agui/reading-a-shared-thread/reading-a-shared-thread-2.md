# AG-UI binding: Reading a shared thread (2 of 9)

[All parts](../reading-a-shared-thread.md)

- **The log goes through the reader projection** (`orch_app::reader`): a person's messages are by **"the owner"**, never an e-mail;
  the thread's `thread_forked`, `ui_catalog`, `thread_shared` and `thread_unshared` events are replaced by an inert event with the same
  `seq` (so numbering and a client's cursor hold, and the AG-UI projection says nothing for it); a step has its label and state and,
  for a **public** reader, no input, output or detail unless `sharing.public.stepIo`; a file is not named to a public reader unless
  `sharing.public.files`. The `href` of a kept file a reader is given names **the link's own route** (`/api/shared/{token}/artifacts/{sha256}` on the
  signed-in stream, `/api/public/shared/{token}/artifacts/{sha256}` on the public one, and in the pages of history and their carry), not the owner's
  `/api/threads/{id}/artifacts/{sha256}`, which is a 404 for somebody who has the link and not the thread; nothing else of a frame depends on it
  (`orch_agui_projection::FileRoute`). A public reader is not shown where the agent's disk was: `/work/workspaces/<id>` reads `…` in an artifact's text,
  a check's and a rework's findings and a step's label. Free text is shown as the owner wrote it.
