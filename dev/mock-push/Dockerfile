# The mock Web Push service of the local stack and its TLS maker, one image (dev/README.md, "Mock push service"). Dev only: no chart renders either.
#
#   `mock-push-init`: `sh init-tls.sh /tls` makes a throwaway CA and a certificate for `mock-push` into /tls, once per volume.
#   `mock-push`: `node server.mjs`, the push service the e2e scenario of the notifications (cargo xtask dev e2e notify) points a device at.
#
# node:26-alpine3.23 and its digest: the base of dev/model-unwrap/Dockerfile. openssl comes from Alpine's own repository.
FROM node:26-alpine3.23@sha256:b8c56f4bf34a261b6f580d6b0bc56cee3bd0271208a8457935d47d5778b411cc
RUN apk add --no-cache openssl
WORKDIR /app
COPY server.mjs first-run-hook.mjs init-tls.sh ./
ENV NODE_ENV=production TLS_PORT=8443 HEALTH_PORT=8080
EXPOSE 8443 8080
# The image's `node` user, numeric so that a runtime can check it.
USER 1000:1000
ENTRYPOINT ["node", "server.mjs"]
