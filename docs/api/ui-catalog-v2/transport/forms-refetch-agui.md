# The forms catalog, the refetch and AG-UI

## The forms catalog of an ask

v1's [forms catalog](../../ui-catalog-v1/transport/forms-catalog.md), unchanged in meaning. An agent the addressed agent asks is sent `{catalogId: <the thread's id>/forms, protocolVersion: "1.0", components: {Choices: <the thread's Choices schema without show>}}`. It carries the thread's `version` and its own digest, derived at every send and never recorded. It is a v2 document, so it carries `protocolVersion`.

## 6. The refetch

The agent asks for the thread's current catalog with `get_ui_catalog` on the [thread tools](../../thread-tools-v1.md). It answers with the v2 document in `catalog`. The tool's input and output do not change, so `thread-tools` stays v1.

## 7. In AG-UI

v1's [section 7](../../ui-catalog-v1/transport/refetch.md), unchanged: `ui_catalog` produces no frame, and `STATE_SNAPSHOT` carries `snapshot.thread.uiCatalog = {catalogId, version, digest}`. The capabilities document lists `custom["https://agents.vymalo.com/a2a/extensions/ui-catalog/v2"] = {}` and `custom["https://a2ui.org/a2a-extension/a2ui/v1.0"] = {supportedCatalogIds}` when the live card lists them ([capabilities](../../agui/reading-a-shared-thread/capabilities-document.md)). The surface travels as before, `ACTIVITY_SNAPSHOT{activityType: "a2ui-surface", content: {a2ui_operations}}`, its operations as sent, now `"1.0"`.
