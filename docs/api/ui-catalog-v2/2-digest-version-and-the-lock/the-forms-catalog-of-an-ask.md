# A2A extension: UI catalog (v2): 2. Digest, version and the lock (14 of 15)

[All parts](../2-digest-version-and-the-lock.md)

### The forms catalog of an ask

v1's [forms catalog](../../ui-catalog-v1/4-in-the-log/the-forms-catalog-of-an-ask.md#the-forms-catalog-of-an-ask), unchanged in meaning: an agent the addressed agent
asks is sent `{catalogId: <the thread's id>/forms, protocolVersion: "1.0", components: {Choices: <the thread's Choices
schema without show>}}`, with the thread's `version` and its own digest, derived at every send and never recorded. It is a
v2 document, so it carries `protocolVersion` like the thread's.

## 6. The refetch

The agent asks for the thread's current catalog with `get_ui_catalog` on the [thread tools](../../thread-tools-v1/the-tools.md#get_ui_catalog).
It answers with the v2 document in `catalog`. The tool's own input and output do not change, so `thread-tools` stays v1.
