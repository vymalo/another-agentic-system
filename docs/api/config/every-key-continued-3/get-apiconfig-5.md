# The orchestrator's configuration file: Every key (continued) (10 of 10)

[All parts](../every-key-continued-3.md)

- It is `getConfig` in [`chat.cstack`](../../../../orchestrator/schema/chat.cstack), served by the resource API of every role that serves routes.
  The contract test of the API checks it (200 with exactly `{ "search": …, "ui": … }`, 401 without an identity). A deployment with no
  `ui` section serves the defaults.
</content>
</invoke>
