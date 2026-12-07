# The web-search MCP server of the live stack (compose.live.yaml `searxng-mcp`; dev/README.md, "Web search for real") and, as
# the image ghcr.io/vymalo/another-agentic-system/searxng-mcp (.github/workflows/searxng-mcp.yml), of the deploy chart's
# `webSearch` (deploy/chart/README.md). It has
# no dependencies, only node's own modules, so nothing is installed and there is no lockfile to keep.
#
# node:26-alpine3.23 and its digest: the same base as dev/mock-mcp-search/Dockerfile and dev/smee/Dockerfile (Docker Hub
# registry API, library/node index, verified 2026-12-07).
FROM node:26-alpine3.23@sha256:b8c56f4bf34a261b6f580d6b0bc56cee3bd0271208a8457935d47d5778b411cc
# The base's Alpine packages are refreshed at build time (busybox, libcrypto3, libssl3), and npm is removed: the server runs
# `node` only, and the `tar` inside npm's own node_modules carries fixable HIGH findings that the image scan gate fails on.
RUN apk upgrade --no-cache \
 && rm -rf /usr/local/lib/node_modules/npm /usr/local/bin/npm /usr/local/bin/npx
WORKDIR /app
COPY server.mjs ./
ENV NODE_ENV=production PORT=8080
EXPOSE 8080
# The image's `node` user, numeric so that a runtime can check it.
USER 1000:1000
ENTRYPOINT ["node", "server.mjs"]
