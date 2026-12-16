#!/usr/bin/env sh
# `orchestrator --check` on the dev stack's configuration (ANR-959): the file `compose.yaml` mounts
# is loaded, its `{ env }` and `{ file }` references are resolved against the stack's dummy values,
# and every error is printed — exit 0, or 78 with the list. Nothing is connected and nothing starts.
#
#   ORCH_BIN=./orchestrator/target/debug/orchestrator sh dev/check-config.sh
#
# The values are `compose.yaml`'s own dummies, repeated here so the check runs without docker; they
# are secrets of local development only and are in no deployment.
set -u
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)

bin=${ORCH_BIN:-}
[ -n "$bin" ] && [ -x "$bin" ] || { echo "SKIP  ORCH_BIN is not set or not executable" >&2; exit 77; }

# The dummies of compose.yaml, one per `{ env: NAME }` and per `tokenEnv` the two files name.
DATABASE_URL='postgresql://dev:dev@127.0.0.1:5432/orchestrator'
THREAD_TOOLS_SECRET='dev-thread-tools-secret-0123456789abcdef0123456789abcdef'
SHARING_SECRET='dev-sharing-secret-0123456789abcdef0123456789abcdef'
USER_SECRETS_KEY='0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef'
ACCOUNT_PSEUDONYM_KEY='dev-account-pseudonym-key-0123456789abcdef0123456789abcdef'
WEBHOOK_GENERIC_SECRETS='dev-webhook-secret-0123456789abcdef0123'
WEBHOOK_GITHUB_SECRETS='dev-webhook-secret-0123456789abcdef0123'
WEBSEARCH_TOKEN='dev-search-token'
WEBSEARCH_TENANT='dev'
AGENT_REGISTRY_AGENT_TOKEN='dev-registry-token-0123456789abcdef'
CODER_A2A_TOKEN='dev-coder-token'
CHAT_A2A_TOKEN='dev-chat-token'
RESEARCHER_A2A_TOKEN='dev-researcher-token'
BROWSER_A2A_TOKEN='dev-browser-token'
MOCK_AGENT_TOKEN='dev-mock-token'
MCP_TOKEN_DEV='dev-mcp-token-0123456789abcdef0123456789'
PUSH_ADDRESS_KEY='dev-push-address-key-0123456789abcdef0123456789abcdef'
PUSH_VAPID_KEY='AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA'
export DATABASE_URL THREAD_TOOLS_SECRET SHARING_SECRET USER_SECRETS_KEY ACCOUNT_PSEUDONYM_KEY WEBHOOK_GENERIC_SECRETS \
  WEBHOOK_GITHUB_SECRETS WEBSEARCH_TOKEN WEBSEARCH_TENANT AGENT_REGISTRY_AGENT_TOKEN \
  CODER_A2A_TOKEN CHAT_A2A_TOKEN RESEARCHER_A2A_TOKEN BROWSER_A2A_TOKEN MOCK_AGENT_TOKEN \
  MCP_TOKEN_DEV PUSH_ADDRESS_KEY PUSH_VAPID_KEY

if "$bin" --check --config "$root/dev/orchestrator.yaml"; then
  echo "ok   dev/orchestrator.yaml passes --check"
else
  echo "FAIL dev/orchestrator.yaml does not pass --check"
  exit 1
fi
