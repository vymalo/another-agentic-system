# Thread tools: calling a person's server

Part of [a person's server on the endpoint](own-servers-endpoint.md).

- **`tools/call`.** The lease is taken again for this one call. Nothing is cached, not even between a list and a call.
  - Lease and URL are of one revision. The definition is read again after the lease. If the person edited it meanwhile, the lease is dropped and the whole is done once more. If it moves again the call is not made ("could not be had now").
  - A `bearer` or `oauth2` lease goes as `Authorization: Bearer <token>`. An `api_key` lease goes in the header the person named, value as is. Kind `none` connects with no credential and the broker is not asked.
  - The call is one step with `icon: "mcp-server:<u-id>"`.
- **Re-checked at each call:** the server is still attached, its owner still owns it and the feature is still on. A detached or deleted server is gone from the endpoint (`-32602`, no step, no lease).
- **A revoked `tools.user.add`.** The relay knows the owner's identity but not their roles, so it cannot see this. The application does. It acts on the next message, steer, Stop and send, UI action or fork of an owner who lost the permission. It takes their servers off the thread in the same commit, before the message (`tools_detached`). So the job reads a set without them.
- A running job keeps its servers until it ends. A system-started job uses the set the person's last message left. `userToolServers.enabled: false` stops every call at once.
