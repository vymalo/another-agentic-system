# Usage: what the sandbox figures count

Part of [usage (v1)](../usage-v1.md).

- **Command time, not pod lifetime.** The clock starts when the agent starts a command and stops when it has exited. A command stopped by a timeout or cancel counts until it stopped. A pod's start-up, idle wait before reaping, and the tail before deletion are not counted. The deployment absorbs them in its price per second.
- **One entry per shape.** A shape is the pair `cpuMillis`, `memoryBytes` the pod reserved. A deployment that changes its pod template between two commands of one run adds an entry. For CPU-seconds, a client multiplies `cpuMillis / 1000` by `milliseconds / 1000` per entry and sums.
- **A sub-agent's commands are counted with its parent's**, as its tokens are. Commands that run at the same time are summed (a sub-agent's beside its parent's, in the run's one pod). So `milliseconds` can exceed the run's duration, and a client never reads it as that duration.
- **It can be lower than what the cluster ran.** It counts the commands the agent kept (a retried call reports the try kept). It truncates to whole milliseconds. It counts the pod template's requests, not the pod a namespace's defaults admitted (adam-rs ADR 0043, "What the number misses").

The price of a CPU-second or a GiB-second is the deployment's and belongs to the usage record, not to this contract.
