# A2A extension: thread tools (v1): Trying it, part 15

Part 15 of [A2A extension: thread tools (v1): Trying it](trying-it.md).

The process exits with 78 (as for other configuration errors) when the surface is mounted without a key; when the URL
is set without a key or the key without a URL; when the previous key is set without a current one, is the current one,
or is too short; and for a bad URL, lifetime or host. The A2A adapter mints whenever the key and the URL are set, so
every role gets the same variables: **workers mint, the control plane serves**. That is why naming the surface
`thread-tools` in `ORCH_SURFACES` requires the key and the URL in **every** role (a worker mounts no routes, but it is
the one that mints), and why a process that does not name the surface still reads and checks them when they are set
(another replica serves the endpoint). The default for `THREAD_TOOLS_ALLOWED_HOSTS` is the host of the URL, with the
port when the URL names one; a name without a port matches any port. A build without the Cargo feature
`surface-thread-tools` does not read these variables and naming the surface is refused.
