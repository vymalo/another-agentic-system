# Setup and builder methods

```rust
use orch_agent_adam::{EngineAgentClient, HostToolSpec, host_tools};
use orch_agent_adam::adam_engine::Engine;
use orch_agent_adam::adam_store_sqlite::SqliteStore;

let tools = host_tools(specs, Arc::new(my_browser));
let engine = Engine::builder(Arc::new(SqliteStore::open("agent.sqlite")?), agent, model, "default")
    .models(profiles.clone()).turn_keys(keys).tools(tools).start().await?;
let client = EngineAgentClient::new(engine, "adam")
    .with_description("adam, on this device")
    .with_models(&profiles, "default")        // model-pick/v1
    .with_input_modes(vec!["image/png".into()]) // file-refs/v1
    .with_prompt_signer(signer)
    .with_run_follower(runs);
let directory = AgentDirectory::new(vec![AgentEntry { endpoint: client.endpoint(AgentId::new("helper")), name: "Helper".into() }]);
let embed = Embedded::open("orch.sqlite", person, directory, client).await?;
```

What each method does: [builder methods](builder.md).
