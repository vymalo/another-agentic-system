# A2A extension: UI catalog (v2): 2. Digest, version and the lock (15 of 15)

[All parts](../2-digest-version-and-the-lock.md)

## 7. In AG-UI

v1's [section 7](../../ui-catalog-v1/4-in-the-log/6-the-refetch.md#7-in-ag-ui), unchanged: `ui_catalog` produces no frame, and `STATE_SNAPSHOT` carries
`snapshot.thread.uiCatalog = {catalogId, version, digest}`. The capabilities document lists
`custom["https://agents.vymalo.com/a2a/extensions/ui-catalog/v2"] = {}` and
`custom["https://a2ui.org/a2a-extension/a2ui/v1.0"] = {supportedCatalogIds}` when the live card lists them
([`agui.md`](../../agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)). The surface travels as before, `ACTIVITY_SNAPSHOT{activityType:
"a2ui-surface", content: {a2ui_operations}}`, its operations as sent, now `"1.0"`.
