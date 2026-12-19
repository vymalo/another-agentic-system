# Schedules: the erase of an account, and the reaper

Part of [a person's schedules (v1)](../schedules-v1.md), [stopping](stopping.md).

## The erase

`eraseAccount` stops every schedule of the person (`person_erased`) before it erases anything. If the store cannot stop them, the erase stops with nothing erased.

A firing that read its schedule earlier loses its claim (it wins only while `active`) and makes no thread. A claim marks a firing in flight until its message is written, or 45 seconds if its worker dies. Each firing holds its own mark. After the stop the erase checks the marks. While one is left, it is refused as busy (`account_busy`) with nothing erased. The person retries, and the erase then deletes the thread that firing wrote. An agent-kept schedule has no claim: its import sets the same mark before it writes the thread, and writes nothing once the schedule is stopped. Step 3 deletes the schedules.

## A stopped schedule the agent keeps

An agent keeps the clock of its own schedule, so stopping the row does not stop the agent. A reaper reads the stopped rows whose copy at the agent is not yet deleted. It calls `delete` of `schedules/v1` for each, at the pace of the agent poll.

- An agent that says it holds no such schedule counts as having deleted it.
- If the agent is down, the row waits and the delete is retried. A firing the agent runs meanwhile is dropped, not recorded in the person's thread.
- A schedule made with an API key is never kept by the agent (`agent_schedules_not_for_keys`), so it needs no reaper.

## Metrics

`schedules_stopped_total{reason}`, `schedules_held_total{reason}` and `schedules_fired_total` ([Metrics](../metrics.md)). A log line names the schedule and the reason, never the prompt, the key or the roles.
