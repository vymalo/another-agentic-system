# AG-UI binding: A2UI (generative UI) (11 of 14)

[All parts](../a2ui-generative-ui.md)

The projector keeps, per surface, the operations received so far. A snapshot carries all of them, so a
client that holds only the last snapshot of a surface renders it completely, and a viewer that connects
late or resumes with a cursor gets the same story. A surface whose operations are not `"1.0"` — one of a thread from
before the cutover — is relayed as the log holds it, so a client can show it as made by an earlier version, and an action
on it is refused ([Surfaces from before the cutover](../../ui-catalog-v2/8-what-the-web-does-with-a-surface/9-surfaces-from-before-the-cutover.md#9-surfaces-from-before-the-cutover)). A surface keeps only the operations that are **alive**: a `createSurface` for a surface the projector holds starts it over,
so the operations before it are dropped, and a `deleteSurface` ends the surface. The alive operations are capped at
256 KiB (`MAX_SURFACE_BYTES`, 262,144 bytes); past that the viewer gets one `vymalo.error` line, the surface keeps its last good snapshot and
its later updates are not shown, until a `createSurface` starts it over (then it is shown again if the new copy fits). The projector also knows which surfaces the thread has and the dialect
each speaks — `"1.0"`, or one from before the cutover — and the inbound side uses that to refuse an action on the older
ones.
