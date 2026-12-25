# toolServers: signed requests, one address per cloud agent

Off by default. For a service that [verifies signed requests](../../signed-tool-requests-v1.md) and holds something of one person at each address, such as a bridge to their messages elsewhere.

`toolServers[].signing.perAgent: true` gives each cloud agent an address of its own: `url`, a `/`, and what its owner wrote in `toolBindings`. The signature covers that whole path.

```yaml
toolServers:
  - id: messages
    name: Messages
    url: http://messages.internal:8332/mcp/telegram
    protocol: "2026-07-28"
    signing:
      key: { file: /run/secrets/orchestrator/messages-signing-key }
      audience: messages-bridge
      perAgent: true
cloudAgents:
  toolServers: [messages]
```

In the Helm chart: `orchestrator.toolServers.messages`, off by default.

## Who gets the tools

Only the person who created the cloud agent, and only in a thread of theirs that nobody else has written in. Everywhere else the tools are not on the endpoint, and the server gets no request.

Somebody else has written in a thread when:

- a GitHub run started it, or a GitHub comment or review was delivered to it;
- it was imported from a file;
- a cloud agent somebody else made was asked in it, is on its team, or leads it and asks this one;
- it is a fork or a helper thread of such a thread.

**Not counted:** what a tool reads, such as a web page, a message on this server or the report of a check. Text from outside can still steer the agent, so give the server no tool that acts without the person's yes. A GitHub review delivered before release 0.57 isn't counted either.

A person who shares such a thread shows the agent's answers to those who open the link.

The signature names the person and not the agent. A creator could write somebody else's address in their agent. That person's signature would then go with it, and the server could not tell. So the orchestrator refuses it. [The person's stamp](../../thread-tools-v1/person-stamp.md) names the agent, so a server that reads it can serve other people too.

**Refused** at start:

- with `agents` or `defaultFor`;
- when `cloudAgents.toolServers` doesn't list the server.
