# Run

Back to [Concepts](../concepts.md). ADR numbers are in the [ADR index](../architecture/09-architecture-decisions.md).

## Run

One stretch of a thread as an AG-UI client sees it, from `RUN_STARTED` to the event that ends it. A job and a run need not match. When the agent asks a question the run ends, and the answer opens the next run of the same job.

::: in-depth When a run is open
A run is open exactly while the thread is `queued`, `working` or `verifying`. An event that arrives when none is open gets a run of its own, closed at once. [AG-UI binding](../api/agui/ids/outbound-log-event--ag-ui.md#outbound-log-event--ag-ui), ADR 0012.

The credential broker's "run" is another thing: its id is the agent's A2A task id (ADR 0084, ADR 0089, both **proposed**).
:::
