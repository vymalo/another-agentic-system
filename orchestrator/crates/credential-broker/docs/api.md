# API and settings

```rust
let broker = Broker::builder(secrets, definitions, egress_policy)   // S, D, EgressPolicy
    .clock(clock)                       // default SystemClock
    .config(BrokerConfig::default())
    .lookup(SystemLookup)               // how a name becomes addresses
    .build()?;                          // Result<Broker<S, D, C>, BuildError>
```

| Item | What |
|---|---|
| `Broker<S, D, C>` | Implements `CredentialBroker` and the marker `KeepsCredentials` (which `UserTools::full` asks for and `NoBroker` lacks). In the service it is the only holder of the sealed secret store. `Clone` is cheap and shares the single-flight table (one process); build another per replica |
| `BrokerConfig` | `with_client_name`, `with_client_metadata_url`, `with_refresh_margin`, `with_lease_ttl`, `with_flow_ttl`, `with_timeouts`, `with_max_response_bytes`. `build` checks every duration is above zero and under its bound (`MAX_LEASE_TTL`, `MAX_FLOW_TTL`, `MAX_REFRESH_MARGIN`, `MAX_TIMEOUT`), the size is in `1..=MAX_RESPONSE_BYTES` and the document URL is at most 2 KiB (`BuildError::Config`, `ClientMetadataUrl`; also `Http`) |
| `HostLookup`, `SystemLookup` | How a host becomes addresses. The guard judges the addresses and the connection goes to those alone. A lookup over `LOOKUP_TIMEOUT` (5 s) is cut |
| `egress_refusal(&CredentialError)` | the `EgressRefusal` behind an `Unavailable`, found in the error chain. The API shows a person `public_reason()`, never `rule()` (ADR 0046 departure 17) |

Settings: [defaults and bounds](settings.md).
