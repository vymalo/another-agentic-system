# The orchestrator's configuration file: userToolServers (15 of 15)

[All parts](../usertoolservers.md)

The section is **checked whether it is on or off** (a typo in a list is heard now, not on the day it is turned on), except the rule about `toolServers` ids, which only the feature being on makes. What the broker is allowed to be tuned to (lease and flow lifetimes, timeouts, response size) has no key: the defaults of [`orch-credential-broker`](../../../../orchestrator/crates/credential-broker/README.md) stand. `userToolServers.enabled` is read once at startup, so a change is a restart; **setting it back to `false` stops every lease of a person's server at once** (nothing is built to lease from).
