# A2A extension: UI catalog (v1): 1. The catalog (1 of 13)

[All parts](../1-the-catalog.md)

## 1. The catalog

`catalogId` is `https://agents.vymalo.com/a2ui/catalogs/chat`. It is stable: versions are told apart by `version`
and `digest`. The canonical document is exactly an A2UI inline catalog, `{"catalogId": …, "components": {…}}`
([A2UI's `Catalog`](../verified-and-unverified-2026-10-01/verified-and-unverified-2026-10-01.md#verified-and-unverified-2026-10-01)), and nothing else: `functions` and `theme` are refused in
v1. Rules for the document:
