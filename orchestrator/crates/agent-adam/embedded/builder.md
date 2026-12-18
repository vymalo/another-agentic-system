# Builder methods

| Item | What |
|---|---|
| `EngineAgentClient::new(engine, name)` | serves `AgentTransport::Local { name }`; `endpoint(id)` makes one for the directory. Cheap to clone |
| `with_description(text)` | the card's description |
| `with_models(&ModelProfiles, default)` | `model-pick/v1`: every valid profile alias with its endpoint label, and the default. A profile's reasoning levels also offer `reasoning/v1`. A message's level must be one its model lists, or the send is refused; the engine checks again |
| `with_input_modes(types)` | input modes and `file-refs/v1`: a file goes to the engine by id, never read |
| `with_prompt_signer(Arc<dyn PromptSigner>)` | `statement(&SendRequest, text)` signs each message (`Say::with_prompt_statement`); one that cannot be signed fails, never sent unsigned |
| `with_run_follower(Arc<dyn RunFollower>)` | `follow(run, Option<&ThreadId>)` when a stream starts; the guard drops when it ends |
| `host_tools(specs, Arc<dyn HostTools>)` | the application's tools as adam tools: `HostToolSpec { name, description, parameters }`; `HostTools::call(HostToolCall { run, call_id, name, arguments })` returns `Text` or `Error`. `run` is the root run |
| `engine()` | the engine |
