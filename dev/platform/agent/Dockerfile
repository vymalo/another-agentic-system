# The image of the agents that web/e2e-platform makes: it answers the probes and serves an agent card, and does nothing
# else. The operator starts a folder agent as `tini -- adam-agent` and an A2A image by its entrypoint, on port 8080.
# It ends at the SIGTERM (a process 1 with no handler would hold its pod for the whole grace period).
#
# busybox 1.37.0 from Google's mirror of Docker Hub, the pin the platform's own cluster tests use.
FROM mirror.gcr.io/library/busybox:1.37.0@sha256:bdf57e528e45e4433820e045b29b4597825a1c9e38353532d90a01445013f82e
RUN mkdir -p /www/.well-known /usr/local/bin \
 && echo ok > /www/healthz \
 && echo '{"name":"stub","description":"answers the probes","version":"0.0.0","supportedInterfaces":[{"url":"http://localhost:8080/a2a","protocolBinding":"JSONRPC","protocolVersion":"1.0"}],"capabilities":{"streaming":true},"defaultInputModes":["text/plain"],"defaultOutputModes":["text/plain"],"skills":[{"id":"stub","name":"Stub","description":"does nothing","tags":["stub"]}]}' > /www/.well-known/agent-card.json \
 && printf '#!/bin/sh\ntrap exit TERM\nhttpd -f -p 8080 -h /www &\nwait\n' > /usr/local/bin/adam-agent \
 && printf '#!/bin/sh\nshift\nexec "$@"\n' > /usr/local/bin/tini \
 && chmod 0755 /usr/local/bin/adam-agent /usr/local/bin/tini
USER 10001:10001
ENTRYPOINT ["/usr/local/bin/adam-agent"]
