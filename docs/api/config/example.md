# Configuration: an example

Part of [the configuration file](../config.md).

The full example, every main section, is a file of its own, because it is too long for a page: [`examples/config/orchestrator.yaml`](../examples/config/orchestrator.yaml). A test loads it, so it cannot drift from the types. The start of it:

```yaml
version: 1
server:
  listen: 0.0.0.0:8080
  surfaces: [agui, mcp, thread-tools, webhook-generic, webhook-github]
  publicUrl: https://chat.example.com
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
```

Each other section has its own page: [keys and sections](keys-and-sections.md).
