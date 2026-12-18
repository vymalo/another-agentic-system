# 3. The secrets

Part of [Deploy to a cluster](../deploy.md). The chart holds no secret. Each `ExternalSecret` reads **properties** of one JSON entry of your store, named by `externalSecrets.key`. With the values of [step 4](values.md) the chart renders four (names read from the rendered chart):

| `ExternalSecret` | Properties |
|---|---|
| `another-agentic-orchestrator` | `thread_tools_secret`, `chat_a2a_token` |
| `another-agentic-oauth2-proxy` | `oauth2_client_secret`, `oauth2_cookie_secret` |
| `another-agentic-chat` | `chat_a2a_token`, `model_api_key` |
| `another-agentic-db-agent` | `agent_db_password` |

That is six properties. `oauth2_client_secret` comes from Keycloak and `model_api_key` from your model provider. You make the other four ([lengths and formats](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-aws-secret)). These print random values (ran):

```sh [terminal]
openssl rand -hex 32   # thread_tools_secret, chat_a2a_token, agent_db_password: one run each
openssl rand -hex 16   # oauth2_cookie_secret
```

**Write all six before you install**: one missing property stops the whole Secret from syncing. That is External Secrets behaviour ([chart README](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-key-of-the-stored-secrets-adr-0046-slice-3)); *unverified* here.

How you write them depends on your store, so there is no command here. The chart's own deployment uses AWS Secrets Manager; any store must answer `remoteRef.property` (*unverified*). An option you turn on later may read more properties. Next: [the values](values.md).
