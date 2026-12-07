# smee-client for the `smee` profile of compose.yaml (dev/README.md, "Going live"): it forwards the webhooks
# that smee.io holds for a channel to the orchestrator. The project publishes no container image (verified
# 2026-09-30: no probot/smee-client on Docker Hub; the only one, deltaprojects/smee-client, was last pushed
# in 2020), so this is the node image with the npm package, both pinned.
#
# node:26-alpine3.23 and its digest: Docker Hub registry API, library/node index, 2026-12-07 (verified).
# smee-client 5.0.0 is the `latest` dist-tag on npm (published 2025-11-13; needs node ^20.18 or >=22).
FROM node:26-alpine3.23@sha256:b8c56f4bf34a261b6f580d6b0bc56cee3bd0271208a8457935d47d5778b411cc
RUN npm install --global --ignore-scripts --no-audit --no-fund smee-client@5.0.0
COPY entrypoint.sh /usr/local/bin/smee-entrypoint.sh
USER 1000:1000 # the image's `node` user, numeric so that a runtime can check it
ENTRYPOINT ["/bin/sh", "/usr/local/bin/smee-entrypoint.sh"]
