# A model address per chat in the chart

`orchestrator.modelRelay` renders `modelRelay` of the orchestrator's configuration ([what it is](../../docs/api/model-relay-v1.md)). Off by default: the map is empty and no key is written.

The map is written as it is, with [the keys of the contract](../../docs/api/model-relay-v1/configuration.md). This chart has one model endpoint, `default`, at `orchestrator.tasks.baseUrl`.

It needs `orchestrator.leaf.enabled`, the surface `thread-tools` and an image that knows the key. An older image exits with 78.

A role of `auth.roles` takes `models`, the ids its people may use. Without it they may use all of them.

Layer `tests/model-relay.values.yaml` to try it.
