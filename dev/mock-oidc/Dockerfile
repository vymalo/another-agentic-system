# The mock OpenID Connect issuer of the local stack (dev/README.md, "Sign in: a mock issuer and oauth2-proxy"). It has no
# dependencies, only node's own modules, so nothing is installed and there is no lockfile to keep.
#
# node:26-alpine3.23 and its digest: the same base as dev/mock-mcp-search/Dockerfile and dev/smee/Dockerfile (Docker Hub
# registry API, library/node index, verified 2026-12-07).
FROM node:26-alpine3.23@sha256:b8c56f4bf34a261b6f580d6b0bc56cee3bd0271208a8457935d47d5778b411cc
WORKDIR /app
COPY server.mjs users.json ./
ENV NODE_ENV=production PORT=8080
EXPOSE 8080
# The image's `node` user, numeric so that a runtime can check it.
USER 1000:1000
ENTRYPOINT ["node", "server.mjs"]
