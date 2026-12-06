# The dev stack's two helpers for the orchestrator's own leaf (ADR 0126), one image. Dev only: no chart renders either.
#
#   `leaf-init`: `sh init-leaf.sh` makes a throwaway Ed25519 key and a self-signed certificate into /leaf, so that the
#   orchestrator's `leaf.source: files` has a leaf in the compose stack. The key is made at each `up` of an empty volume and
#   never leaves the stack.
#   `model-unwrap`: `node server.mjs`, the shim between the orchestrator and the scripted `mock-model`. The orchestrator signs
#   each utility model call (titles, descriptions, suggestions) on the compact signed wire, which wiremock cannot read; the shim
#   takes a single signed message apart and forwards its JSON body, with the headers, to the mock, so the e2e scripts read the
#   plain request in the mock's journal. It does not check the signature (the unit and integration tests of the orchestrator
#   do), and it refuses a call that is not signed. A signed STREAM (a body over 4 KiB) is answered 501: no scenario sends one.
#
# node:24-alpine3.23 and its digest: the base of dev/mock-oidc/Dockerfile. openssl comes from Alpine's own repository.
FROM node:24-alpine3.23@sha256:9ec4a2e289874ed0d722e1772ec2de45d2801541db8612f3638b26f128c69ac2
RUN apk add --no-cache openssl
WORKDIR /app
COPY server.mjs cbor.mjs init-leaf.sh ./
ENV NODE_ENV=production PORT=8080
EXPOSE 8080
USER 1000:1000
ENTRYPOINT ["node", "server.mjs"]
