# The PostgreSQL image

Part of the [chart](../README.md).

`database.imageName` defaults to a pinned CloudNativePG standard image (tag and digest; `cargo xtask chart render-check` asserts it). To move it, change the tag and digest together. CNPG 1.30 runs PostgreSQL 15 to 18, so the default is 18; a PostgreSQL 19 standard image waits for CNPG 1.31. A major move is CNPG's offline in-place upgrade; take a new base backup after it. **PostgreSQL 18 is the floor** ([ADR 0107](../../../docs/architecture/09-architecture-decisions.md)): the orchestrator refuses an older server at its first migration and exits 78, and the render refuses first a `database.imageName` whose tag is below 18 or names no major (no tag, a digest alone, `latest`); empty is CloudNativePG's own default image, which the chart does not check. The orchestrator's own tests run on PostgreSQL 18.7 and 19.0, and the local stack on 19.0.
