# A2A extension: UI catalog (v1): The plan (4 of 13)

[All parts](../the-plan.md)

- **Pinned in the thread's panel**: the **latest plan of the thread** (the plan surface sent last) is the **Plan** tab of the panel
  ([`web/DESIGN.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/DESIGN.md#panel)), a third tab beside Activity and Sources that exists only while the thread has a plan, with
  its progress (`2/5`) after its name. It shows the newest copy, the same one the newest drawing does. A thread may hold several plans
  (`plan-a`, then `plan-b`), each with its drawings; **the pinned one is the newest plan that still exists**: when the plan sent last was
  deleted (`deleteSurface`) the one before it is pinned, and with none there is no tab. A plan the agent deleted draws nothing. The tab says
  its progress after its name only when there is something to count (a total of 0, say every item dropped, says nothing).
