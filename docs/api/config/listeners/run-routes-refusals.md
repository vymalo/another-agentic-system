# The run routes: refusals and limits

A refusal is one of these slugs. `run_not_bound` is `404`, also for a caller that is not the run's agent, so the answer never says whether a run exists. `lease_expired` is `410`. `account_not_opaque` is `422`. `unavailable` is `503`, among them a model the deployment has no key for (never an empty header). `unauthenticated` is `401`. `not_allowed` is `403`, an agent binding or unbinding.

A configuration that would not run is refused at startup (exit 78 naming the key). The causes are a `listen` that is not a socket address or is `server.listen`. Others are a token under 32 bytes, an `agents` key that is not an agent id, and two callers sharing one token.

**Not here:** caller authentication is one static token per caller (`SharedTokens`), not a TokenReview or mTLS. The model keys are configuration, not a vault. The routes are absent from `chat.cstack` on purpose.
