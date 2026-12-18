# The orchestrator's configuration file: toolServers (8 of 15)

[All parts](../toolservers.md)

The test `the_secrets_are_the_thirty_the_contract_names` keeps the list, and it is the authority.
A server's `bearer` and each of its `headers` are two of the **fourteen** secrets of the contract.
They are the ten of ADR 0032, the two here and the two of `sharing`.
Each is a reference, resolved at startup. An error names the key and the variable or path, never a value. `--print-config` prints the reference.
The public part of each server is what reaches the application: `id`, `name`, `description`, `icon`, `tools`, `agents`, `defaultFor` and the timeout.
`GET /api/tool-servers` shows the first four and `agents`, never the URL, a header or a credential.
A server the deployment stops listing stays attached to the threads that have it, and the thread keeps its attachments.
Their agents are no longer told of it, and a person can detach it.
