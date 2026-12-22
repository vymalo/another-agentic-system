#!/usr/bin/env bash
# `codec-json` off removes cratestack-codec-json from orch-sdk's graph; on (the default) keeps it. Run from the orchestrator directory.
set -euo pipefail
has() { cargo tree -p orch-sdk "$@" -e normal --prefix none 2>&1 | grep -q '^cratestack-codec-json '; }
has && echo "ok: default features keep cratestack-codec-json" || { echo "FAIL: default lost cratestack-codec-json"; exit 1; }
if has --no-default-features --features cbor-field-paths; then echo "FAIL: codec-json off still has cratestack-codec-json"; exit 1; fi
echo "ok: codec-json off has no cratestack-codec-json"
