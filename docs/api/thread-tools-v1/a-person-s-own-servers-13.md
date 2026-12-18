# A2A extension: thread tools (v1): A person's own servers, part 13

Part 13 of [A2A extension: thread tools (v1): A person's own servers](a-person-s-own-servers.md).

```mermaid
sequenceDiagram
  accTitle: Interaction: a person's own servers
  autonumber
  participant A as Agent
  participant R as Relay (RelayTools)
  participant D as Definitions
  participant B as Credential broker
  participant C as Guarded client
  participant S as The person's server
  participant L as Event log

  A->>R: tools/call u-…__search
  R->>R: mode() first, then: attached? owned by the owner?
  R->>D: get(owner, server)
  R->>L: step running (icon mcp-server:u-…, input)
  R->>R: a place among requests in flight (4 a person, 16 in all, 10 s)
  R->>R: connected? egress lists?
  R->>B: lease(owner, server)
  B-->>R: a bearer or header value (short-lived)
  R->>D: get again: still the revision of the lease?
  R->>C: call_tool(endpoint with the lease)
  C->>C: check_url, the resolved address, the peer address
  C->>S: the request with the credential (no redirect, 4 MiB cap)
  alt 401, or 403 with a challenge, and the kind holds a credential
    S-->>C: Unauthenticated
    R->>D: set_state(needs_reauth) on the endpoint's revision
    R->>L: step failed
    R-->>A: isError, sign in again
  else 403 with no challenge
    S-->>C: Forbidden
    R->>L: step failed
    R-->>A: isError, the server refused, the call did not run
  else it answers
    S-->>R: result
    R->>L: step completed (output, cut to 8 KiB)
    R-->>A: the whole result
  end
```

Next: [part 15](a-person-s-own-servers-15.md).
