# Access tier: 5. The agent's duties

Part of [access tier (v1)](../access-tier-v1.md).

1. **Never exceed the tier.** Work done through a child counts as the agent's own. Under `plan`, the agent asks no sub-agent or other agent to change anything.
2. **Say which tier it worked under.** When the request activated the extension, the task's `metadata` carries `{"tier": "<tier>"}` under the URI.
   - It goes on the first `Task` of the stream and again whenever the tier changes.
   - It is never higher than the one named.
   - When the tier mattered to an answer, the answer says so in words.
3. **Refuse clearly when a request needs more.** The agent does not do the act. It says what it did not do, why and which tier the act needs, then does the rest. This is an ordinary answer, not an A2A error, and it does not fail the task.

Example, under `auto`: "I did not delete `acme/old-widgets`. Deleting a repository needs the bypass tier and I am working under auto. Pick bypass and send it again if you want it deleted. The other changes are done: ..."

| Situation | The agent answers |
|---|---|
| The named tier is one it does not honour | An A2A error (its choice which; the orchestrator does not read it) |
| Activated, and `tier` is missing or not one of the four | An A2A error |
| A request needs a higher tier than the one in force | An answer that declines the act and names the tier |
| The extension is not activated | It reads no tier and works under `default` |
