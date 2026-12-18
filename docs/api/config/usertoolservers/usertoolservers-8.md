# The orchestrator's configuration file: userToolServers (8 of 15)

[All parts](../usertoolservers.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
|  `userToolServers.oauth.clientMetadataUrl` | an `https` URL with a host and a path (not just `/`), at most 2 KiB, no user name, password or fragment; none. The URL of this orchestrator's **Client ID Metadata Document**: with it, an authorization server that supports such documents is given the URL as the `client_id` and registers nothing; without it that step of the registration order is skipped (a pre-registered client, and dynamic registration, remain). | — | now (slice 4c)  |
