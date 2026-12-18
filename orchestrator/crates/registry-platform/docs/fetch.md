# Fetching and freshness

![Registry copy states](states.svg)

Reads happen on `list` or `get`. A fresh copy answers with no request. A stale one is asked about with `GET` (`Accept: application/linkset+json`, bearer, `If-None-Match` or `If-Modified-Since`); `304` renews it and `200` replaces it. A failure gives no agents and marks the source unavailable.

- **Live, in this process only.** A copy is fresh for the response's `max-age` less its `Age`, never longer than `PlatformConfig::max_age` (`AGENT_REGISTRY_MAX_AGE_SECS`, 60 s). Without `max-age`, or with `no-cache` or `no-store`, every read asks again. The copy is never written to a database or file.
- **Single flight.** Readers that arrive during a fetch share its outcome, a failure included: eight readers of a dead registry wait for one timeout.
- **Fail closed, never stale.** A failed read (no connection, timeout, redirect, a status other than 200 or 304, a media type other than `application/linkset+json`, an unreadable or oversized document) makes the source unavailable and drops the copy; `stale-if-error` and `stale-while-revalidate` are not read. `list` then gives no agents with a status saying why, and `get` is `Err`, so a caller never says "no such agent" while the registry is down.
- A person may be told: "could not be reached", "refused the orchestrator's credentials" (401 or 403), "a document this build cannot read". Never a URL; the log gets the cause, query left out.
- **The token goes to the configured URL only.** It is sensitive in the request, a redirect is never followed, and `Debug` prints `<redacted>`.
