# orch-app: a person's own cloud agents

The service of ADR 0131. The crate's [README](README.md) has the rest of the crate.

`CloudAgentService` (`src/cloud_agents.rs`) is the service behind `createCloudAgent`, `listMyCloudAgents`, `updateCloudAgent`, `deleteCloudAgent` and `getCloudAgentOffer`. The composition root builds it over a `CloudAgentStore`, a `CloudAgents` platform adapter and a `TierSource`, and puts it in `AppConfig::cloud_agents`. With none, every `App::*_cloud_agent` method answers `CloudAgentRefusal::Off` (`cloud_agents_off`). It checks the form in the core and derives the id `k-<owner hex 24>-<6 of a-z and 0-9>`. It reads the caller's tier for the limit it sends the platform; with no `cloudAgents.limit` it sends none, and the orchestrator never counts. It takes the person's lock around the platform's write. A row with no platform agent lists as `failed`. Another person's id is `CloudAgentRefusal::NotFound`. The tests are in `tests/cloud_agents.rs`.
