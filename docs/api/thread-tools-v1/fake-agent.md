# Thread tools: trying it

Part of [the endpoint](endpoint.md).

The test support's fake agent (`orch-fake-agent`, `FAKE_AGENT_EXTENSIONS=thread-tools`, or `FakeAgentOptions::extensions` in a Rust test) lists the extension. It records each message's grant (`threadTools` in its `/__control/<agent>/calls`). Its `thread-tools` script is what an agent does with it:

- it calls the endpoint with rmcp's client and lists the tools.
- it calls `get_ui_catalog` twice, the second time with the digest it was given.
- it reports one line, such as `thread-tools: tools=get_ui_catalog,turn_output; catalog=<id> v2 <digest>; again unchanged=true`, `no catalog: this thread has no UI catalog; answer in text`, or `no grant`.

In the dev stack ([`dev/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/dev/README.md#the-thread-tools)) every orchestrator process has `THREAD_TOOLS_SECRET` and `THREAD_TOOLS_URL=http://orchestrator:8080`, and `orchestrator` serves the endpoint (the edge does not route it). An agent of the stack that lists the extension receives the grant.
