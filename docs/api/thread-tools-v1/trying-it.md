# A2A extension: thread tools (v1): Trying it

This page is part of [A2A extension: thread tools (v1)](../thread-tools-v1.md).

## The message (continued)

### Trying it

The fake agent of the test support (`orch-fake-agent`, `FAKE_AGENT_EXTENSIONS=thread-tools`, or `FakeAgentOptions::extensions`
in a Rust test) lists the extension, records the grant of each message (`threadTools` in its `/__control/<agent>/calls`),
and its `thread-tools` script is what an agent does with it: it calls the endpoint with rmcp's own client, lists the tools,
calls `get_ui_catalog` twice (the second time with the digest it was given) and reports one line, for example
`thread-tools: tools=get_ui_catalog,turn_output; catalog=<id> v2 <digest>; again unchanged=true`, or `no catalog: this thread has no UI
catalog; answer in text`, or `no grant`. In the dev stack ([`dev/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/dev/README.md#the-thread-tools)) every
orchestrator process has `THREAD_TOOLS_SECRET` and `THREAD_TOOLS_URL=http://orchestrator:8080`, and `orchestrator` serves
the endpoint (the edge does not route it); an agent of the stack that lists the extension receives the grant.

Next: [The token](trying-it-2.md).
