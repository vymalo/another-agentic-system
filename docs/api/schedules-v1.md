# A person's schedules (v1)

- **Status:** ⚠️ partial · built in the orchestrator, with a web screen at `/schedules`. Agent-kept schedules (`source: "agent"`) are tested against a fake agent only. *Unverified:* a deployed stack, and an adam-rs agent serving `schedules/v1` (adam-rs PR 820, not in the pinned image); only CI runs `cargo xtask dev e2e schedules` and `cargo xtask dev e2e agent-schedules`.
- **Covers:** `listSchedules`, `createSchedule`, `getSchedule`, `deleteSchedule` (`/api/schedules`). MUST, SHOULD and MAY are as in RFC 2119.

A schedule sends a prompt to an agent at chosen times, in one thread of the person's. It needs nothing from the agent: the orchestrator sends a plain A2A message.

A schedule is **its owner's alone**. Nobody else lists, reads or deletes it, `admin` included: another person's is `404`.

More: [the object](schedules-v1/object.md), [state fields](schedules-v1/state-fields.md), [timetables](schedules-v1/timetables.md), [when it fires](schedules-v1/when-it-fires.md), [one firing](schedules-v1/firing.md), [credential](schedules-v1/credential.md), [stopping](schedules-v1/stopping.md), [agent-kept schedules](schedules-v1/agent-kept.md), [pause and resume](schedules-v1/pause.md), [routes and refusals](schedules-v1/routes.md), [the web screen](schedules-v1/web.md).

For agents: [schedules](../../.agents/docs/api/schedules-v1.md).
