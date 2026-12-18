# The orchestrator's configuration file: dacPlaneProvisioner (4 of 4)

[All parts](../dac-plane-provisioner.md)

An active record is ready when its authenticated card advertises the expected A2A 1.0 JSON-RPC
endpoint and that endpoint answers an authenticated, read-only task probe. The orchestrator
resumes a suspended agent before submitting new work. Existing task reads and cancellation
can use a suspended record. Private dispatch checks the record and its pinned endpoint on each
use. Review decisions remain in dac-plane.
