# Every key: modelRelay

`modelRelay` ([ADR 0063](../../../architecture/09-architecture-decisions.md)) gives an agent whose card lists `model-relay/v1` one OpenAI-compatible endpoint per thread. **Absent, the default, it is off:** no route is mounted and no message changes.

Its keys, an example and what the section needs are on [the contract's page](../../model-relay-v1/configuration.md). It has no name in `server.surfaces`, and [the agents' listener](../listeners/agents-listener.md) serves it when there is one. A build without the feature `surface-model-relay` refuses the section (exit 78).
