# Fetching and freshness

![Registry copy states](states.svg)

Reads happen on `list` or `get`. A fresh copy answers with no request. A stale one is asked about with `GET` (`Accept: application/linkset+json`, bearer, `If-None-Match` or `If-Modified-Since`); `304` renews it and `200` replaces it. A failure gives no agents and marks the source unavailable.

- **Live, in this process only.** A copy is fresh for the response's `max-age` less its `Age`, never longer than `PlatformConfig::max_age` (`AGENT_REGISTRY_MAX_AGE_SECS`, 60 s). Without `max-age`, or with `no-cache` or `no-store`, every read asks again. The copy is never written to a database or file.
- **A new agent answers at once.** When `get` misses in a fresh copy that is a second old or more, it asks the registry again (`ASK_AGAIN_AFTER`, `src/client.rs`). So ids that nobody lists cost at most one conditional request a second. If that request fails, the copy is dropped, as on any failed read.
- **Single flight.** Readers that arrive during a fetch share its outcome, a failure included: eight readers of a dead registry wait for one timeout.
- **Fail closed, never stale.** A failed read makes the source unavailable and drops the copy. Failures are no connection, a timeout and a redirect. Others are a status other than 200 or 304, a media type other than `application/linkset+json`, and an unreadable or oversized document. `stale-if-error` and `stale-while-revalidate` are not read. `list` then gives no agents with a status saying why. `get` is `Err`. So a caller never says "no such agent" while the registry is down.
- A person may be told: "could not be reached", "refused the orchestrator's credentials" (401 or 403), "a document this build cannot read". Never a URL; the log gets the cause, query left out.
- **The token goes to the configured URL only.** It is sensitive in the request, a redirect is never followed, and `Debug` prints `<redacted>`.
