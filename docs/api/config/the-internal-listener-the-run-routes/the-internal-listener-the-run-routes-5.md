# The orchestrator's configuration file: The internal listener (the run routes) (5 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

A refusal is one of the ruled slugs: `run_not_bound` (`404`, also for a caller that is not the run's agent, so the answer never
says whether a run exists), `lease_expired` (`410`), `account_not_opaque` (`422`), `unavailable` (`503`, among them a model the deployment has no key for: never
an empty header), `unauthenticated` (`401`) and `not_allowed` (`403`, an agent binding or unbinding). A configuration that would not
run is refused at startup, exit 78 naming the key: a `listen` that is not a socket address or that is `server.listen`, a token
shorter than 32 bytes, a key of `agents` that is not an agent id, and two callers sharing one token (the door compares the
orchestrator's first, so one caller would answer as another).
