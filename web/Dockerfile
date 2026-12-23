# syntax=docker/dockerfile:1.7
# Build context is the REPOSITORY ROOT (the API client is generated from the CrateStack schemas in
# orchestrator/schema, ADR 0125):
#   docker build -f web/Dockerfile -t web .
FROM node:26-trixie-slim AS base
ENV PNPM_HOME=/pnpm \
    PATH=/pnpm:$PATH \
    NEXT_TELEMETRY_DISABLED=1
# Node 25 and later no longer ship corepack: install the pinned release, then enable it (pnpm comes from `packageManager`).
RUN npm install --global --no-audit --no-fund corepack@0.37.0 && corepack enable

FROM base AS deps
WORKDIR /app/web
COPY web/package.json web/pnpm-lock.yaml web/pnpm-workspace.yaml ./
# patchedDependencies (pnpm-workspace.yaml) must be on disk when pnpm resolves the install
COPY web/patches ./patches
RUN --mount=type=cache,id=pnpm,target=/pnpm/store pnpm install --frozen-lockfile

FROM base AS build
WORKDIR /app
COPY orchestrator/schema/ orchestrator/schema/
COPY web/ web/
COPY --from=deps /app/web/node_modules web/node_modules
WORKDIR /app/web
# Runs gen:api (the clients from ../orchestrator/schema/*.cstack, by `cratestack generate-typescript`), then `next build`, a static export to out/ (ADR 0047), then
# scripts/csp-meta.ts, which writes each page's script hashes into it (the content security policy's meta half).
# NEXT_PUBLIC_SIGN_IN_PATH is the edge's sign-in path (oauth2-proxy: /oauth2/start); Next inlines it
# at build time, so it is a build argument. Empty (the default): a 401 is an error line, not a redirect.
ARG NEXT_PUBLIC_SIGN_IN_PATH=""
# NEXT_PUBLIC_BUILD_REVISION is the commit this image is built from (the workflow passes the sha). Next inlines it, and the web
# sends it as the header `X-Web-Revision` when it asks for a thread export, so the file says which web saved it (ADR 0053).
# Empty (the default): the export says `unknown`.
ARG NEXT_PUBLIC_BUILD_REVISION=""
RUN pnpm build

# The screenshots' generator (`cargo xtask ci screens`): the same base and the same locked dependencies as the build, plus the
# Playwright browser and the fonts it installs, so the images of e2e/__screens__/ come from one environment and not from a host.
# Not part of the runtime image: nothing below `runtime` copies from it.
FROM base AS screens
ENV CI=true \
    PLAYWRIGHT_BROWSERS_PATH=/ms-playwright
# ImageMagick compares the stills (scripts/screens-compare.sh: at most 0.1 % of the pixels beyond 8/255 by default). Debian bookworm's
# package, so the base tag above pins its version; the check prints it. Before `COPY web/` so a change of the web keeps this layer.
RUN apt-get update && apt-get install -y --no-install-recommends imagemagick \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY orchestrator/schema/ orchestrator/schema/
COPY web/ web/
COPY --from=deps /app/web/node_modules web/node_modules
WORKDIR /app/web
RUN pnpm exec playwright install --with-deps chromium
# the screens are written to e2e/__screens__/; the script mounts a directory there
CMD ["sh", "-c", "pnpm gen:api && pnpm screens"]

# The Caddy binary, built here and not taken from the image: Caddy 2.11.9 (the newest 2.x, 2026-11-16) still links
# golang.org/x/net v0.60.0, which has fixable HIGH CVEs (CVE-2026-78661, and CVE-2026-97044, -97047, -97048, -97049 and
# -97053, fixed in v0.64.0), so the module is replaced by v0.64.0 with xcaddy. Drop the `--replace` when a Caddy release carries
# x/net v0.64.0 or later. It also links
# github.com/klauspost/compress v1.20.1, which has the fixable HIGH CVE-2026-116591 (zstd denial of service, fixed in
# v1.20.2; found by Trivy on 2026-12-11), so that module is replaced by v1.20.5, the newest v1.20 patch. Drop that
# `--replace` too once a Caddy release carries v1.20.2 or later. The builder image is the same release as the runtime's,
# by tag and digest, except that the builder digest is the 2026-12-13 rebuild of the same tag, which has Go 1.27.5 (the
# earlier one had Go 1.27.4, whose standard library has the same CVEs).
FROM caddy:2.11.9-builder-alpine@sha256:9b3b78b3c3217d80a9c3b1ed0bef225f88a08b13b6ab49d2acb9c25236ce2d8b AS caddy
RUN xcaddy build v2.11.9 --replace golang.org/x/net=golang.org/x/net@v0.64.0 \
    --replace github.com/klauspost/compress=github.com/klauspost/compress@v1.20.5 --output /usr/bin/caddy

# The runtime is Caddy serving the export (web/Caddyfile): no Node, no node_modules. The same Caddy release as the chart's edge,
# pinned by tag and digest, with the `caddy` binary of the stage above and the Alpine packages upgraded (busybox, libcrypto3,
# libssl3: a base rebuilt after the tag was cut carries their fixes). It listens on 3000 as an unprivileged user and writes
# nothing (`persist_config off`, no certificates).
FROM caddy:2.11.9-alpine@sha256:003a97808e781aa9f7e75cc2f43d34d461099031faf5e20faefb9f61126836f0 AS runtime
RUN apk upgrade --no-cache
COPY --from=caddy /usr/bin/caddy /usr/bin/caddy
COPY web/Caddyfile /etc/caddy/Caddyfile
COPY --from=build /app/web/out /srv
# The issuer's origin, which the policy lets the page connect to (the chart sets it in browser mode); empty: this origin only.
ENV WEB_CSP_CONNECT_SRC="" \
    XDG_CONFIG_HOME=/tmp/caddy-config \
    XDG_DATA_HOME=/tmp/caddy-data
USER 1000:1000
EXPOSE 3000
CMD ["caddy", "run", "--config", "/etc/caddy/Caddyfile", "--adapter", "caddyfile"]
