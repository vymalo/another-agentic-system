# orch-app: artifacts by name, default servers

## A thread's artifacts, by name

`App::thread_artifacts` serves `listThreadArtifacts`. One bounded store read takes the newest 1000 `artifact` events of a thread the caller owns (`artifact.read`). `fold_artifacts` groups those that carry a file by name and numbers versions. The same content twice in a row is one version. Nothing new is stored. [Contract](../../../docs/api/artifact-versions-v1.md).

`App::import_thread` serves `importThread`: [import notes](import.md). Four methods serve `/api/files/...` over `PersonFiles`: [person's files](person-files.md).

## Servers attached by default

`ToolServerInfo.default_for` (a new field: use `..ToolServerInfo::new(id, name)`) lists the agents whose new threads start with the server attached (`toolServers[].defaultFor`).

- `create_thread_as` adds those servers to the ones the person asked for and checks them as one set, in the first commit.
- `attached_by_default(agent)` is true only for a server that `allows` that agent. `["*"]` is every agent (`EVERY_AGENT`), still bounded by `allows`. A fork adds no default. Tests: `tests/tools.rs`.
