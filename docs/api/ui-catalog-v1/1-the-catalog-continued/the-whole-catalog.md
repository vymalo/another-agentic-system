# A2A extension: UI catalog (v1): 1. The catalog (continued) (5 of 8)

[All parts](../1-the-catalog-continued.md)

#### The whole catalog

The page holds the schema of `Choices` and the five components' vocabulary is in the sections above; **the whole catalog is one file**, `web/src/features/chat/lib/a2ui/catalog/catalog.json` of this repository, with its version and digest in `catalog.lock.json` next to it (version 8: `sha256:22c333102bed676791dc9d47f21fc0a39be6e5062ef2c52f5a599ecca1b8341d`). At run time it is delivered to an agent in the message (`inlineCatalogs`) or by `get_ui_catalog` ([section 6](../4-in-the-log/6-the-refetch.md#6-the-refetch)). The digest is computed as [section 2](../the-plan/2-digest-version-and-the-lock.md#2-digest-version-and-the-lock) says; **a client of the catalog does not need to compute it**: the screen that owns the catalog and the orchestrator that records it do, and a reader that wants to know whether its copy is current compares the `digest` it was sent.
