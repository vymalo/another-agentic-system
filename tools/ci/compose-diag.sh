#!/bin/sh
# Diagnostics for the compose jobs of CI. Never fails: a diagnostic must not change a job's result.
#
#   compose-diag.sh snapshot <label>   save the logs and the health of every container of the project now
#   compose-diag.sh health             print the health of every container that has a healthcheck
#   compose-diag.sh print              print the saved snapshots
#
# A later step may recreate a container and its log goes with it, and `docker compose logs` reads only the
# containers that exist at the end. A snapshot taken before that step keeps what the old container said.
# Snapshots go to $COMPOSE_DIAG_DIR (default: $RUNNER_TEMP/compose-diag, else /tmp/compose-diag).
# A step's $COMPOSE_FILES (its -f overlays), when set, is passed to every `docker compose` call, so the
# services only an overlay defines are read too.
dir=${COMPOSE_DIAG_DIR:-${RUNNER_TEMP:-/tmp}/compose-diag}
cmd=${1:-}

dc() {
  # shellcheck disable=SC2086 # $COMPOSE_FILES is a list of -f words, split on purpose
  docker compose ${COMPOSE_FILES:-} "$@"
}

health() {
  # Name, state and the health block (status, FailingStreak and the last five probe outputs), when there is one.
  for id in $(dc ps --all -q 2>/dev/null); do
    h=$(docker inspect --format '{{json .State.Health}}' "$id" 2>/dev/null) || continue
    [ -n "$h" ] && [ "$h" != "null" ] || continue
    n=$(docker inspect --format '{{.Name}} ({{.State.Status}})' "$id" 2>/dev/null)
    echo "== health of $n"
    echo "$h"
  done
}

case "$cmd" in
  snapshot)
    label=$(printf '%s' "${2:-snapshot}" | tr -c 'A-Za-z0-9._-' '-')
    mkdir -p "$dir" 2>/dev/null || exit 0
    {
      echo "# snapshot '$label' at $(date -u +%Y-%m-%dT%H:%M:%SZ)"
      dc ps --all 2>&1
      health 2>&1
      echo "== logs"
      dc logs --no-color --timestamps 2>&1
    } >"$dir/$label.log" 2>&1 || true
    ;;
  health)
    health || true
    ;;
  print)
    for f in "$dir"/*.log; do
      [ -f "$f" ] || continue
      echo "::group::saved snapshot $(basename "$f")"
      cat "$f"
      echo "::endgroup::"
    done
    ;;
  *)
    echo "usage: compose-diag.sh snapshot <label> | health | print" >&2
    ;;
esac
exit 0
