#!/bin/sh
# Waits for the image one image workflow pushed for a commit, and prints its digest (ADR 0106, .github/workflows/release.yml).
#
#   sh tools/wait-for-image.sh <orchestrator.yml|web.yml> <image> <commit> [seconds]
#
# The registry decides, not the run's conclusion: `<image>:sha-<7 of commit>` there means the run pushed it. While that commit's
# run on main is still going, the script waits (60 s between looks, at most [seconds], default 9600). It stops with exit 1 as soon
# as the run is over and the tag is missing (a red check, a cancelled run), or when no run exists after 20 minutes. Release pull
# requests use it so that their check is pending while the image builds and red only when the image will not come.
# Needs docker buildx, gh (GH_TOKEN, `actions: read`) and jq. GITHUB_REPOSITORY names the repository.
set -eu

if [ "$#" -lt 3 ] || [ "$#" -gt 4 ]; then
  echo "usage: $0 <workflow.yml> <image> <commit> [seconds]" >&2
  exit 2
fi
workflow=$1
image=$2
commit=$3
limit=${4:-9600}
ref="$image:sha-$(printf '%.7s' "$commit")"
err=$(mktemp)
trap 'rm -f "$err"' EXIT

digest_of() { docker buildx imagetools inspect "$1" --format '{{json .Manifest}}' 2> "$err" | jq -er .digest; }

started=$(date +%s)
while ! digest_of "$ref"; do
  now=$(date +%s)
  run=$(gh run list --repo "$GITHUB_REPOSITORY" --workflow "$workflow" --commit "$commit" --event push --limit 1 \
    --json databaseId,status,conclusion --jq '.[0] | select(.) | "\(.databaseId) \(.status) \(.conclusion)"')
  if [ -z "$run" ]; then
    if [ $((now - started)) -gt 1200 ]; then
      echo "::error::no run of $workflow on a push of $commit after 20 minutes: start it, then re-run this check" >&2
      exit 1
    fi
  else
    read -r run_id run_status run_conclusion <<EOR
$run
EOR
    if [ "$run_status" = completed ]; then
      digest_of "$ref" && exit 0
      echo "::error::$workflow run $run_id for $commit ended '$run_conclusion' and $ref is not in the registry ($(cat "$err")). Re-run its failed jobs, then re-run this check. Do not merge the release before." >&2
      exit 1
    fi
  fi
  if [ $((now - started)) -gt "$limit" ]; then echo "::error::$ref did not appear within $limit seconds" >&2; exit 1; fi
  echo "waiting for $ref ($workflow: ${run:-no run yet})" >&2
  sleep 60
done
