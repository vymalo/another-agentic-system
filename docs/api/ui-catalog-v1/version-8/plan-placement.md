# Where the person finds a plan

- **In the conversation**, one drawing per stretch ([rule 4](surface-again.md)): a section "Plan from <the agent>". The newest drawing changes in place; an earlier one stays, under "This plan was updated further down.".
- **Pinned in the thread's panel** ([`web/DESIGN.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/DESIGN.md#panel)): the **latest plan** (sent last) is the **Plan** tab, a third tab beside Activity and Sources that exists only while the thread has a plan, with its progress (`2/5`) after its name, only when there is something to count (a total of 0 says nothing). It shows the newest copy, the same the newest drawing does. With several plans (`plan-a`, then `plan-b`) **the pinned one is the newest that still exists**: when the last sent was deleted (`deleteSurface`) the one before is pinned; with none there is no tab. A deleted plan draws nothing.
- **Announced, politely** ([the announcer](plan-announcer.md)).
