# The gate

Back to [Verifying and rework](verifying.md).

## Only pushed work is verified

(ADR 0018, 2026-10-04; completed 2026-10-07 by a status note.) An agent that finishes an attempt with no `branch` artifact gave an answer. It may be a question, a demo or an investigation. The thread is `Done` with no rework and no `check_result`, in any job. Still failing: a `branch` artifact the gate cannot use, and a rework of a pushed commit. A check that also fails on the base commit (the agent marks it `preexisting`) does not fail the work.

## Sources and attempts

A gate can require, in any combination:

- CI on the pushed commit, by signed webhook (ADR 0017);
- the agent's own reported checks;
- a verifier agent.

The default gate is empty, which is today's behaviour. Attempts are 3 by default, at most 10. A target or thread may add sources, never remove one its target requires. The gate applies to each job: attempts restart at 1. Verifications are counted per thread (ADR 0020).

## What the chat shows

- The pill **Checking the work…** while the gate runs.
- Checks, with the findings of a failed one, as steps in the **Activity** tab; so are CI reports and each rework ("Checks failed — trying again (2/3)"). The header has no attempt counter.
- Activities `vymalo.check`, `vymalo.rework`, `vymalo.ci`: [AG-UI](../../api/agui.md).
