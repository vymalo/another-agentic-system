# Catalog 9

Catalog 9 is the whole document: `catalog.json` of version 8 (`web/src/features/chat/lib/a2ui/catalog/catalog.json` at `536b6b1`, digest `sha256:22c333102bed676791dc9d47f21fc0a39be6e5062ef2c52f5a599ecca1b8341d`) with one line added, `"protocolVersion": "1.0"`. No component changes. The web's `catalog.json` is this block, and adam-rs vendors it as `catalog-v9.json` (adam-rs ADR 0056, decision 6).

The block `catalog-9` is a file of its own, because it is too long for a page: [`examples/ui-catalog/catalog-9.json`](../../examples/ui-catalog/catalog-9.json).

It validates against A2UI's `catalog_definition.json` at the pinned commit with no error (*verified 2026-11-19*, Python `jsonschema` 4.26.0, Draft 2020-12; the schemas are on [what was verified](../web/verified.md)).
