# Surfaces in the projection

The projector keeps, per surface, the operations received so far. A snapshot carries all of them, so a client that holds only the last snapshot renders the surface completely, and a late or resuming viewer gets the same story.

![States of a surface in the projection](surface-lifecycle.svg)

- **Alive operations only.** A `createSurface` for a surface the projector holds starts it over and drops the operations before it; a `deleteSurface` ends it (its snapshot ends in the delete). A later operation for that id is a new surface under a new message id.
- **Cap.** Alive operations are capped at 256 KiB (`MAX_SURFACE_BYTES`, 262,144 bytes). Past that the viewer gets one `vymalo.error` line, the surface keeps its last good snapshot and later updates are not shown, until a `createSurface` starts it over (shown again if the new copy fits).
- **Dialect.** The projector knows which surfaces the thread has and the dialect each speaks (`"1.0"`, or one from before the cutover). A surface whose operations are not `"1.0"` is relayed as the log holds it, so a client can show it as made by an earlier version ([before the cutover](../../ui-catalog-v2/web/before-the-cutover.md)); an action on it is refused.
- **A payload naming several surfaces** is cut per surface, so each snapshot names one and a client can skip its dead part.

