#!/bin/sh
# Assertions on the rendered chart: the properties the design depends on, so a careless edit to the templates or values
# fails CI instead of exposing the deployment. Needs `helm`, `grep`, `awk`, `sed`, `cmp` and `cargo` (the sections that are in Rust, and the goldens).
#
#   sh deploy/chart/tests/render-check.sh            (from the repository root)
#
# The base render is examples/netcup.values.yaml: the values of the Application on netcup, with placeholders for the model.
set -eu

# deploy.yml wraps Helm to give positive CI renders test-only mobile identities. This suite deliberately checks that a
# deployment without those identities is refused, so every invocation here must reach Helm directly.
export AGENTIC_SKIP_MOBILE_LINK_FIXTURE=1

here=$(cd "$(dirname "$0")" && pwd)
chart="$here/.."
repo=$(cd "$chart/../.." && pwd)
base_source="$chart/examples/netcup.values.yaml"
# Most cases below prove an optional subsystem is absent. The production default is the opposite: mobile links are live
# and deliberately refuse a render until the owner supplies real app identities. Keep that baseline proof below while
# layering the explicit off fixture for unrelated chart cases and their historical goldens.
base=$(mktemp)
cp "$base_source" "$base"
printf '\nmobileAppLinks:\n  enabled: false\n' >> "$base"
out=$(mktemp)
cfg=$(mktemp)
sec=$(mktemp)
sec2=$(mktemp)
inj=$(mktemp)
trap 'rm -f "$base" "$out" "$cfg" "$sec" "$sec2" "$inj"' EXIT
fail=0

check() { # check <description> <command...>
  desc=$1; shift
  if "$@" >/dev/null 2>&1; then
    echo "ok   $desc"
  else
    echo "FAIL $desc"
    fail=1
  fi
}
has() { grep -Eq -- "$1" "$out"; }
lacks() { ! grep -Eq -- "$1" "$out"; }
count() { [ "$(grep -Ec -- "$1" "$out")" -eq "$2" ]; }
cfg_has() { grep -Eq -- "$1" "$cfg"; }
cfg_lacks() { ! grep -Eq -- "$1" "$cfg"; }
fails() { ! "$@"; }
# all_in <file> <pattern>...: every pattern has a match in the file.
all_in() { f=$1; shift; for p in "$@"; do grep -Eq -- "$p" "$f" || return 1; done; }
out_all() { all_in "$out" "$@"; }
cfg_all() { all_in "$cfg" "$@"; }
sec_all() { all_in "$sec" "$@"; }
# line_after <file> <anchor> <n> <pattern>: the line <n> lines after EVERY line that matches <anchor> matches <pattern>, and there is such an anchor.
# all_in (above) says only that each pattern is somewhere, so it passes when two values are swapped between their keys; this says which key holds which.
line_after() { awk -v a="$2" -v n="$3" -v p="$4" '{ l[NR] = $0 } $0 ~ a { seen = 1; want[NR + n] = 1 } END { for (i in want) if (l[i] !~ p) bad = 1; exit !(seen && !bad) }' "$1"; }
# render [helm args]: the base render into $out; render_fails: it must not render.
render() { helm template another-agentic-system "$chart" --namespace another-agentic-system -f "$base" "$@" > "$out"; }
renders() { helm template another-agentic-system "$chart" --namespace another-agentic-system -f "$base" "$@" >/dev/null 2>&1; }
# doc <Kind> [name]: the YAML document(s) of one kind (and name) from the render.
doc() {
  awk -v k="$1" -v n="${2:-}" '
    function flush() {
      if (buf ~ ("(^|\n)kind: " k "\n") && (n == "" || buf ~ ("(^|\n)  name: " n "\n"))) printf "%s", buf
      buf = ""
    }
    /^---$/ { flush(); next }
    { buf = buf $0 "\n" }
    END { flush() }' "$out"
}
dhas() { doc "$1" "$2" | grep -Eq -- "$3"; }
# dlacks <Kind> <name> <regex>: the document has no line that matches.
# shellcheck disable=SC2329 # only `check` calls it, by name
dlacks() { ! doc "$1" "$2" | grep -Eq -- "$3"; }
dlacks() { ! doc "$1" "$2" | grep -Eq -- "$3"; }
# The orchestrator's config.yaml and agents.yaml from the ConfigMap, to a file.
config_of() { # config_of <key> <file>
  doc ConfigMap another-agentic-orchestrator | awk -v k="  $1: |" '
    $0 == k { on = 1; next }
    on && /^  [^ ]/ { on = 0 }
    on { sub(/^    /, ""); print }' > "$2"
}

# Sections that have moved to Rust (#1120): tools/xtask/src/chart/render_check/. Each prints its own ok and FAIL lines, at the place it had here.
section() { (cd "$repo" && cargo xtask chart render-check "$1") || fail=1; }

# No secret value anywhere, a production configuration, exposure, images, pods, network policies, and what the values drive.
section baseline

# Helpers of that section that later ones use too.
# An environment variable whose name says secret takes its value from a Secret, never a literal.
literal_secret_env() {
  awk '
    /^ *- name: / { name = $3; next }
    /^ *value: / && name ~ /(SECRET|TOKEN|PASSWORD|KEY|BEARER|DATABASE_URL)/ { print name; bad = 1 }
    { if ($0 !~ /^ *(value|valueFrom):/) name = name }
    END { exit bad ? 0 : 1 }' "$out"
}
# The orchestrator's configuration holds only references where a secret goes (it refuses a plain string at startup too).
plain_secret_in_config() {
  grep -E '^ *(secret|apiKey|bearer|token|password|accessKeyId|secretAccessKey|previousSecret): ' "$cfg" | grep -Ev '\{ (file|env): ' || true
}

# The model's address from the AWS secret; web search and the tool servers; what _validate.tpl stops; one database cluster.
section model-secret
section tool-servers
section refusals
section database

# Helpers of those sections that later ones use too.
refused() { # refused <description> <helm args...>
  desc=$1; shift
  if renders "$@"; then echo "FAIL refused: $desc"; fail=1; else echo "ok   refused: $desc"; fi
}
# refused_says <fixed message text> <description> <helm args...>: the render is refused AND the refusal says that text, so a
# render that fails for another reason does not pass for this one.
refused_says() {
  pat=$1; desc=$2; shift 2
  if helm template another-agentic-system "$chart" --namespace another-agentic-system -f "$base" "$@" 2>&1 >/dev/null | grep -Fq -- "$pat"; then
    echo "ok   refused: $desc"
  else
    echo "FAIL refused: $desc (not refused, or not for the reason '$pat')"; fail=1
  fi
}

# Sharing a thread (ADR 0040); oauth2-proxy's sessions in Redis; tokens in the browser (ADR 0054); the browser agent (ADR 0057).
section sharing
section redis-sessions
section browser-tokens
section browser-agent

# Helpers of those sections that later ones use too.
T=$(printf '\t')
# The edge's Caddyfile, from its ConfigMap (the lines are indented by four spaces; Caddy's own indent is tabs).
# Comments are left out: they say what the routes are, in the words the checks look for.
caddyfile() { doc ConfigMap another-agentic-edge | sed -n 's/^    //p' | grep -Ev "^${T}*#"; }
# block <matcher or empty>: one `handle` of the Caddyfile (`handle {` for the catch-all), up to its closing tab-brace.
block() {
  caddyfile | awk -v h="$1" -v t="$T" '
    $0 == t "handle " (h == "" ? "{" : h " {") { on = 1 }
    on { print }
    on && $0 == t "}" { on = 0 }'
}
# in_block <matcher> <fixed string>: the block has that text. out_of_block: it has none of the extended pattern.
in_block() { block "$1" | grep -Fq -- "$2"; }
not_in_block() { ! block "$1" | grep -Eq -- "$2"; }
# matcher_is <@name> <line>...: the named matcher (`@name {` ... `}`) is exactly these lines, in this order.
matcher_is() {
  _name=$1
  shift
  _want=$(printf '%s\n' "$@")
  _got=$(caddyfile | awk -v m="$_name" -v t="$T" '$0 == t m " {" { on = 1; next } on && $0 == t "}" { on = 0 } on { sub("^" t t, ""); print }')
  [ "$_got" = "$_want" ]
}
# refused_saying <description> <words of the refusal> <helm args...>: the render fails, and with that reason (not another check's).
refused_saying() {
  desc=$1; words=$2; shift 2
  if why=$(helm template another-agentic-system "$chart" --namespace another-agentic-system -f "$base" "$@" 2>&1 >/dev/null); then
    echo "FAIL refused: $desc"; fail=1
  elif printf '%s' "$why" | grep -Fq -- "$words"; then
    echo "ok   refused: $desc"
  else
    echo "FAIL refused: $desc, but not for that reason: $(printf '%s' "$why" | tail -n 1)"; fail=1
  fi
}

# ---- Artifacts in S3, and RustFS (ADR 0032, amended 2026-10-09): `orchestrator.artifacts.store`, `rustfs.enabled`, fs and off by default --------
section artifacts-s3

# ---- The public files host of RustFS (ADR 0058, A5.2): `rustfs.ingress`, and the large-file keys of the orchestrator, all off by default ----------
section files-host

# ---- The Job that moves the directory store's files into the bucket (ADR 0058, A5.4): `orchestrator.artifacts.migrate`, off by default ----------
section migrate

# ---- The keys of the stored secrets (ADR 0046, slice 3): `orchestrator.userSecrets`, off by default -------------------------------------
section user-secrets

# ---- Calls from the apps (ADR 0047): `orchestrator.cors.allowedOrigins`, empty by default ---------------------------------------
section cors

# ---- Claimed Android/iOS HTTPS link (ADR 0047) ----------------------------------------------------------------------
section mobile-links

# ---- Backups of the database cluster (issue #151; README.md, "Backups"): `backup.enabled`, off by default ---------------------------------
section backups

# ---- The chat agent's folder is the dev stack's ------------------------------------------------------------------------
section chat-folder

# ---- Agents with other names (ADR 0049) ----------------------------------------------------------------------------------
section agent-names

# ---- A limit per client address at the Ingress (issue #284): `ingress.rateLimit`, off by default ---------------------------------------------------
section rate-limit

# ---- Example alert rules (ANR-339; README.md, "Alert rules"): `alerts.enabled`, off by default ---------------------------------------------------------
section alerts

# ---- Scaling the database: `database.instances`, `database.resources` and the connection pooler (issue #290; README.md, "Scaling the database") -------------
section db-scaling

# Two values files the checks below layer.
internal_values="$chart/tests/internal.values.yaml"
bff_values="$chart/tests/bff-only.values.yaml"

# ---- The run routes' internal listener (ADR 0084 decision 5, cards ANR-378 and ANR-578): off by default, on by values ---
section run-routes

# ---- The platform's agent registry (ANR-685): off by default, on by values ---------------------------------------------------
section agent-registry

# ---- A person's own agents on the platform (ANR-1655, ADR 0022): off by default, on by values --------------------------------
section provisioner

# ---- A person's own cloud agents (ADR 0131): off by default, passed through when the value is set -----------------------------
section cloud-agents

# ---- The orchestrator's own service account and signing leaf (ADR 0126) ---------------------------------------------------------
section leaf

# ---- A person's own coder on dac-plane (ADR 0124): off by default, on by values; needs an image built with ORCH_FEATURES=provisioner-dac-plane ----
section dac-plane

# ---- The OpenBao secret store (ANR-709, ADR 0046): `orchestrator.secrets.store`, postgres by default -----------------------------
section openbao

# ---- The model-credential injector (ADR 0084, S9): off by default, on by values ------------------------------------------
section injector

# ---- The BFF-only shape: the web and the edge off (card ANR-655, tests/bff-only.values.yaml) ------------------------------
section bff-only

# ---- `orchestrator.basePath` (`server.basePath`, the owner's decision of 2026-12-03) ---------------------------------------------
section base-path

# ---- An external database: `database.external` (README.md, "An external database") ---------------------------------------------------------
# On: no CNPG Cluster, Database, Pooler or role, and the orchestrator mounts the key of the deployer's Secret. Off (the default): nothing of it, and the
# Cluster and the `<cluster>-app` Secret are what they were (the goldens above hold the rest byte for byte).
check "external: values.yaml leaves it off, with no Secret named and the key uri" sh -c "
  awk '/^  external:\$/ {f=1} f && /enabled: false/ {a=1} f && /existingSecret: \"\"/ {b=1} f && /uriKey: uri/ {c=1} END {exit !(a && b && c)}' '$chart/values.yaml'"
render
check "external: off, the Cluster is rendered and the orchestrator reads its app Secret's uri" sh -c "
  [ \"\$(grep -Ec '^kind: Cluster\$' '$out')\" -eq 1 ] && grep -Eq 'secretName: another-agentic-db-app\$' '$out'"
render --set database.external.enabled=true --set database.external.existingSecret=orchestrator-database --set chat.enabled=false
check "external: no Cluster, no Database, no Pooler and no ObjectStore" lacks '^kind: (Cluster|Database|Pooler|ObjectStore|ScheduledBackup)$'
check "external: the orchestrator mounts the deployer's Secret, key uri, at the file it always read" sh -c "
  grep -Eq '^            secretName: orchestrator-database\$' '$out' && grep -Eq '^              - key: uri\$' '$out' && ! grep -Eq 'another-agentic-db-app' '$out'"
check "external: the Secret is the deployer's: no ExternalSecret or Secret of the chart is named orchestrator-database" sh -c "
  ! doc ExternalSecret '' | grep -q 'orchestrator-database' && ! doc Secret '' | grep -q 'orchestrator-database'"
render --set database.external.enabled=true --set database.external.existingSecret=orchestrator-database --set chat.enabled=false --set database.external.uriKey=jdbc
check "external: another key is the one mounted" sh -c "grep -Eq '^              - key: jdbc\$' '$out' && grep -Eq '^                path: uri\$' '$out'"
check "external: the configuration still names the file, and holds no URL" sh -c "
  helm template another-agentic-system '$chart' --namespace another-agentic-system -f '$base' --set database.external.enabled=true --set database.external.existingSecret=orchestrator-database --set chat.enabled=false | grep -Eq 'url: \{ file: /run/secrets/db/uri \}' &&
  ! grep -Eq 'postgres(ql)?://' '$out'"
refused_says "database.external.existingSecret must be the name of a Secret" "external, no Secret named" --set database.external.enabled=true
refused_says "database.external.existingSecret must be the name of a Secret" "external, a Secret name with an upper-case letter" --set database.external.enabled=true --set database.external.existingSecret=Orchestrator_DB
refused_says "database.external.uriKey must be a Secret key" "external, a key with a slash" --set database.external.enabled=true --set database.external.existingSecret=x --set chat.enabled=false --set database.external.uriKey=a/b
refused_says "database.external.enabled must be true or false" "external.enabled as the string true" --set-string database.external.enabled=true
refused_says "needs database.pooler.enabled: false" "external with the pooler" --set database.external.enabled=true --set database.external.existingSecret=x --set chat.enabled=false --set database.pooler.enabled=true
refused_says "needs backup.enabled: false" "external with the backups" --set database.external.enabled=true --set database.external.existingSecret=x --set chat.enabled=false -f "$chart/tests/backup.values.yaml"
refused_says "needs chat.enabled: false" "external with the chat agent" --set database.external.enabled=true --set database.external.existingSecret=x
refused_says "needs sharedDatabase.coders empty" "external with a shared coder database" --set database.external.enabled=true --set database.external.existingSecret=x --set chat.enabled=false --set sharedDatabase.coder.enabled=true

# ---- Several orchestrator replicas (owner, 2026-11-28): `orchestrator.replicas`, default 1, no HPA -----------------------------------
s3args="--set orchestrator.artifacts.store=s3 --set orchestrator.artifacts.s3.bucket=agentic-files --set orchestrator.artifacts.s3.endpoint=https://s3.example.org"
orch=another-agentic-orchestrator
render
check "replicas default: one replica and Recreate" dhas Deployment $orch '^  replicas: 1$'
check "replicas default: Recreate" dhas Deployment $orch '^    type: Recreate$'
check "replicas default: no PodDisruptionBudget and no HorizontalPodAutoscaler" lacks '^kind: (PodDisruptionBudget|HorizontalPodAutoscaler)$'
# shellcheck disable=SC2086
render $s3args --set orchestrator.replicas=2
check "replicas 2 with s3: two replicas" dhas Deployment $orch '^  replicas: 2$'
check "replicas 2: RollingUpdate and no Recreate" dhas Deployment $orch '^    type: RollingUpdate$'
check "replicas 2: maxUnavailable 0" dhas Deployment $orch '^      maxUnavailable: 0$'
check "replicas 2: maxSurge 1" dhas Deployment $orch '^      maxSurge: 1$'
check "replicas 2: not Recreate" dlacks Deployment $orch 'type: Recreate'
check "replicas 2: one PodDisruptionBudget" count '^kind: PodDisruptionBudget$' 1
check "replicas 2: the budget allows one pod down" dhas PodDisruptionBudget $orch '^  maxUnavailable: 1$'
check "replicas 2: the budget selects the orchestrator's pods" dhas PodDisruptionBudget $orch 'app.kubernetes.io/component: orchestrator'
check "replicas 2: no HorizontalPodAutoscaler" lacks '^kind: HorizontalPodAutoscaler$'
check "replicas 2 with s3: no artifacts volume claim" lacks '^  name: another-agentic-artifacts$'
refused_says "needs orchestrator.artifacts.store: s3" "2 replicas with the directory store (a ReadWriteOnce volume)" --set orchestrator.replicas=2
# shellcheck disable=SC2086
refused_says "needs auth.browser.enabled: false" "2 replicas with browser tokens (DPoP replay memory is per process)" $s3args --set orchestrator.replicas=2 --set auth.browser.enabled=true
refused_says "must be a whole number from 1 to 10" "replicas 0" --set orchestrator.replicas=0
refused_says "must be a whole number from 1 to 10" "replicas 1.5" --set orchestrator.replicas=1.5
refused_says "must be a whole number from 1 to 10" "replicas as a string" --set-string orchestrator.replicas=2
# An external database behind the deployer's own pooler: `database.external.directUriKey` (docs/api/config.md, "Database behind a pooler").
check "external: values.yaml leaves directUriKey empty" sh -c "awk '/^  external:\$/ {f=1} f && /directUriKey: \"\"/ {c=1} END {exit !c}' '$chart/values.yaml'"
render --set database.external.enabled=true --set database.external.existingSecret=orchestrator-database --set chat.enabled=false
config_of config.yaml "$cfg"
check "external, no directUriKey: no directUrl and one key mounted (as before)" sh -c "! grep -Eq 'directUrl' '$cfg' && ! grep -Eq 'path: direct-uri' '$out'"
render --set database.external.enabled=true --set database.external.existingSecret=orchestrator-database --set chat.enabled=false --set database.external.uriKey=pooled --set database.external.directUriKey=direct
config_of config.yaml "$cfg"
check "external pooler: url is the uri file and directUrl the direct-uri file, both references" cfg_all '^  url: \{ file: /run/secrets/db/uri \}$' '^  directUrl: \{ file: /run/secrets/db/direct-uri \}$'
check "external pooler: the Secret's two keys are mounted, the pooled one as uri and the direct one as direct-uri" sh -c "
  grep -Eq '^              - key: pooled\$' '$out' && grep -Eq '^                path: uri\$' '$out' && grep -Eq '^              - key: direct\$' '$out' && grep -Eq '^                path: direct-uri\$' '$out'"
check "external pooler: no URL in the render, no Cluster, no Pooler" sh -c "! grep -Eq 'postgres(ql)?://' '$out' && ! grep -Eq '^kind: (Cluster|Pooler)\$' '$out'"
refused_says "directUriKey must not be the key of database.external.uriKey" "external, the direct key is the pooled key" --set database.external.enabled=true --set database.external.existingSecret=orchestrator-database --set chat.enabled=false --set database.external.directUriKey=uri
refused_says "database.external.directUriKey must be a Secret key" "external, a direct key with a slash" --set database.external.enabled=true --set database.external.existingSecret=orchestrator-database --set chat.enabled=false --set database.external.directUriKey=a/b

# ---- The orchestrator's pool and statement bound: `orchestrator.database` (docs/api/config.md, "The pool") ----------------------------------------
render
config_of config.yaml "$cfg"
check "pool: the default render writes no pool and no statementTimeoutMs, so the pinned image need not know them" cfg_lacks 'pool:|statementTimeoutMs|maxConnections'
render --set orchestrator.database.pool.maxConnections=20 --set orchestrator.database.pool.minConnections=2 --set orchestrator.database.pool.acquireTimeoutMs=5000 --set orchestrator.database.pool.idleTimeoutMs=60000 --set orchestrator.database.pool.maxLifetimeMs=1800000 --set orchestrator.database.statementTimeoutMs=15000
config_of config.yaml "$cfg"
check "pool: every value is written under database.pool, as an integer" cfg_all '^  pool:$' '^    maxConnections: 20$' '^    minConnections: 2$' '^    acquireTimeoutMs: 5000$' '^    idleTimeoutMs: 60000$' '^    maxLifetimeMs: 1800000$'
check "pool: statementTimeoutMs is written under database" cfg_has '^  statementTimeoutMs: 15000$'
render --set orchestrator.database.pool.maxLifetimeMs=1800000
config_of config.yaml "$cfg"
check "pool: only what is set is written" sh -c "grep -Eq '^    maxLifetimeMs: 1800000\$' '$cfg' && ! grep -Eq 'maxConnections|minConnections|acquireTimeoutMs|idleTimeoutMs|statementTimeoutMs' '$cfg'"
render --set orchestrator.database.statementTimeoutMs=0
config_of config.yaml "$cfg"
check "pool: a statement bound of 0 (none) is written, not dropped" cfg_has '^  statementTimeoutMs: 0$'
render --set orchestrator.database.pool.maxConnections=3 --set orchestrator.database.pool.minConnections=3
check "pool: a minimum equal to the size renders" true
for bad in "pool.maxConnections=1" "pool.maxConnections=1001" "pool.maxConnections=2.5" "pool.minConnections=-1" "pool.acquireTimeoutMs=0" "pool.idleTimeoutMs=-1" "pool.maxLifetimeMs=604800001" "statementTimeoutMs=-1" "statementTimeoutMs=3600001"; do
  refused_says "orchestrator.database." "pool: orchestrator.database.$bad" --set "orchestrator.database.$bad"
done
refused_says "orchestrator.database.pool.maxConnections is a whole number" "pool: a size that is text" --set-string orchestrator.database.pool.maxConnections=ten
refused_says "minConnections (11) must be at most the pool size" "pool: a minimum above the default size of 10" --set orchestrator.database.pool.minConnections=11
refused_says "minConnections (5) must be at most the pool size" "pool: a minimum above the size set" --set orchestrator.database.pool.maxConnections=4 --set orchestrator.database.pool.minConnections=5

# ---- The edge's identity stamp (ADR 0119, amended by ADR 0122): `auth.mode`, `jwt` by default -------------------------------
# Default, the ConfigMap's header and its `auth` section are tests/golden/auth-default.yaml, byte for byte: the text of the chart before
# `auth.mode` was a value, so the default render and the orchestrator's `checksum/config` do not move (with UPDATE_GOLDEN=1 it becomes the
# golden instead). An edge mode writes the default role and needs the agents' listener; what the orchestrator refuses at start is refused
# at render. `auth.edge` (`trustedPeers`) is gone: the network decides who reaches the port that reads the stamp.
auth_section() { # the ConfigMap's emitted comments, then config.yaml's `auth:` up to the next top-level key
  doc ConfigMap another-agentic-orchestrator | grep '^# '
  awk '/^auth:$/ { on = 1; print; next } on && /^[^ ]/ { on = 0 } on' "$cfg"
}
golden_auth() {
  if [ -n "${UPDATE_GOLDEN:-}" ]; then auth_section > "$chart/tests/golden/auth-default.yaml"; else auth_section | cmp -s - "$chart/tests/golden/auth-default.yaml"; fi
}
render
config_of config.yaml "$cfg"
check "edge stamp off by default: the ConfigMap's header and auth section are the golden's, byte for byte (tests/golden/auth-default.yaml)" golden_auth
check "edge stamp off by default: values.yaml says auth.mode jwt, no auth.edge, no default role" sh -c "
  grep -Eq '^  mode: jwt$' '$chart/values.yaml' && ! awk '/^auth:/ { a = 1; next } a && /^[^ #]/ { a = 0 } a' '$chart/values.yaml' | grep -Eq '^  edge:' && grep -Eq '^  defaultRole: null$' '$chart/values.yaml'"
check "edge stamp off by default: no auth.edge key" cfg_lacks '^  edge:$'

# An edge mode needs this chart's edge off (the Caddy edge passes a client's `x-edge-*` headers through): the cases below are the
# BFF-only shape (tests/bff-only.values.yaml: the web and the edge off, `userClaim: sub`) turned into an edge deployment
# (tests/edge-stamp.values.yaml: the agents' listener on, the platform's edge the only caller, no BFF).
edge_values="$chart/tests/edge-stamp.values.yaml"
render -f "$bff_values" -f "$edge_values" --set auth.mode=jwt_or_edge --set orchestrator.agentListener.enabled=true --set auth.defaultRole=user
config_of config.yaml "$cfg"
check "auth.mode jwt_or_edge: auth.mode is jwt_or_edge" cfg_has '^  mode: jwt_or_edge$'
check "auth.mode jwt_or_edge: the token is still read (auth.jwt, userClaim sub)" cfg_all '^  jwt:$' '^    userClaim: "sub"$'
check "auth.mode jwt_or_edge: no auth.edge (the trusted peers are gone)" cfg_lacks '^  edge:$|trustedPeers'
check "auth.mode jwt_or_edge: defaultRole is the role named" cfg_has '^  defaultRole: "user"$'
check "auth.mode jwt_or_edge: the agents' listener is in the configuration" cfg_all '^  agentListener:$' '^    listen: "0\.0\.0\.0:8082"$'
check "auth.mode jwt_or_edge: the ConfigMap's header says auth.mode and defaultRole are values" dhas ConfigMap another-agentic-orchestrator '^# .auth\.mode. and .defaultRole. are values \(ADR 0119\)\.$'
check "auth.mode jwt_or_edge: the header no longer says they are not values" dlacks ConfigMap another-agentic-orchestrator 'are written here and are not values'

render -f "$bff_values" -f "$edge_values" --set auth.mode=edge --set orchestrator.agentListener.enabled=true --set auth.defaultRole=user
config_of config.yaml "$cfg"
check "auth.mode edge: auth.mode is edge" cfg_has '^  mode: edge$'
check "auth.mode edge: no auth.jwt (the orchestrator refuses a section that does nothing)" cfg_lacks '^  jwt:$'
check "auth.mode edge: no auth.edge" cfg_lacks '^  edge:$|trustedPeers'
# Without the thread tools there is no agent to keep off the API port, and no listener is needed.
check "auth.mode edge without the thread tools needs no agents' listener" renders -f "$bff_values" -f "$edge_values" --set auth.mode=edge --set auth.defaultRole=user --set 'orchestrator.surfaces={agui}' --set orchestrator.agentListener.enabled=false

refused_says "auth.mode jwt_or_edge needs edge.enabled: false: this chart's Caddy edge does not strip" "edge stamp: jwt_or_edge with this chart's edge on" --set auth.mode=jwt_or_edge --set auth.userClaim=sub --set orchestrator.agentListener.enabled=true --set auth.defaultRole=user
refused_says "auth.mode edge needs edge.enabled: false: this chart's Caddy edge does not strip" "edge stamp: edge with this chart's edge on" --set auth.mode=edge --set orchestrator.agentListener.enabled=true --set auth.defaultRole=user
refused_says "auth.mode edge needs orchestrator.agentListener.enabled: true while the thread-tools surface is mounted" "edge stamp: auth.mode edge with the agents on the API port" -f "$bff_values" -f "$edge_values" --set auth.mode=edge --set orchestrator.agentListener.enabled=false
refused_says "auth.mode jwt_or_edge needs orchestrator.agentListener.enabled: true while the thread-tools surface is mounted" "edge stamp: auth.mode jwt_or_edge with the agents on the API port" -f "$bff_values" -f "$edge_values" --set orchestrator.agentListener.enabled=false --set auth.mode=jwt_or_edge --set auth.defaultRole=user
refused_says 'auth.defaultRole: "admin" holds admin' "edge stamp: a default role that holds admin, with an edge mode" -f "$bff_values" -f "$edge_values" --set auth.mode=jwt_or_edge --set orchestrator.agentListener.enabled=true --set auth.defaultRole=admin
refused_says 'auth.defaultRole: "admin" holds admin' "edge stamp: a default role that holds admin, with jwt" --set auth.defaultRole=admin
refused_says 'auth.defaultRole: "nobody" is not a role of auth.roles' "edge stamp: a default role auth.roles does not name" --set auth.defaultRole=nobody
refused_says "auth.defaultRole must be null or the name of a role" "edge stamp: an empty default role" --set-string auth.defaultRole=
refused_says "auth.mode must be jwt, jwt_or_edge or edge, got proxy_header" "edge stamp: a header mode" --set auth.mode=proxy_header
refused_says "auth.mode must be jwt, jwt_or_edge or edge, got internal" "edge stamp: the development mode" --set auth.mode=internal
refused_says "auth.edge is gone (auth.edge.trustedPeers, ADR 0122)" "edge stamp: the trusted peers of before, with jwt" --set 'auth.edge.trustedPeers={10.42.0.0/16}'
refused_says "auth.edge is gone (auth.edge.trustedPeers, ADR 0122)" "edge stamp: the trusted peers of before, with an edge mode" -f "$bff_values" -f "$edge_values" --set auth.mode=edge --set orchestrator.agentListener.enabled=true --set 'auth.edge.trustedPeers={10.42.0.0/16}'
refused_says "auth.mode jwt_or_edge needs auth.userClaim: sub" "edge stamp: jwt_or_edge with the e-mail as the user" -f "$bff_values" -f "$edge_values" --set auth.userClaim=email --set auth.mode=jwt_or_edge --set orchestrator.agentListener.enabled=true

# api_rule / agent_rule: the orchestrator's NetworkPolicy from its `ingress:` to the API port's line, and from there to the agents' port's.
# same_objects <golden>: the orchestrator's Service and policies of the last render are the golden's, line for line, blank lines aside (helm
# versions differ on the blank line that ends a document).
same_objects() { (cd "$repo" && cargo xtask chart golden internal) < "$out" | grep -v '^$' > "$out.objects"; grep -v '^$' "$chart/tests/golden/$1" | cmp -s - "$out.objects"; }
api_rule() { doc NetworkPolicy another-agentic-orchestrator | awk '/^  ingress:$/ { on = 1 } on { print } on && /^          port: 8080$/ { exit }'; }
agent_rule() { doc NetworkPolicy another-agentic-orchestrator | awk 'done { print } /^          port: 8080$/ { done = 1 }' | awk '{ print } /^          port: 8082$/ { exit }'; }
api_rule_lacks() { ! api_rule | grep -Eq -- "$1"; }
api_rule_has() { api_rule | grep -Eq -- "$1"; }
agent_rule_all() { r=$(agent_rule); for p in "$@"; do printf '%s\n' "$r" | grep -Eq -- "$p" || return 1; done; }
agent_rule_lacks() { ! agent_rule | grep -Eq -- "$1"; }

# ---- The NetworkPolicy an edge mode needs (ADR 0122): the API port admits the platform's edge alone ---------------------------
# The orchestrator trusts the stamp from the network alone, so an edge mode renders only with the policy on, the edge's pods as the
# API port's only peers, and every agent on the agents' port. The good case is tests/golden/edge-stamp.yaml, byte for byte.
render -f "$bff_values" -f "$edge_values"
check "edge policy: the API port admits the platform's edge alone" api_rule_has 'kubernetes.io/metadata.name: "platform-edge"'
check "edge policy: no BFF, no agent and no other pod on the API port" api_rule_lacks 'name: bff|platform-agents|component: (chat|browser|agent)$|name: coder'
check "edge policy: the agents' port admits the agents" agent_rule_all 'kubernetes.io/metadata.name: "platform-agents"' 'app.kubernetes.io/component: agent$' '^          port: 8082$'
check "edge policy: the agents' port does not admit the edge" agent_rule_lacks 'platform-edge' 
check "edge policy: the Service and the policy are the golden's (tests/golden/edge-stamp.yaml)" same_objects edge-stamp.yaml
# The check of an agent's signature on the thread tools (`orchestrator.agentListener.verify`, ADR 0126 decision 3): OFF by default, so no
# render above has a `verify` key or a volume of it. On, the Redis URL is a file from a Secret, never a value.
verify_on="--set orchestrator.agentListener.enabled=true --set orchestrator.agentListener.verify.enabled=true --set orchestrator.agentListener.verify.redisUrlSecret.name=idp-redis --set orchestrator.agentListener.verify.idpKeys[0]=KGqrXh_xrtPcJ_3nBd_TIJ9WeHGZ_E2yK9yi6A5SKLc"
render -f "$bff_values" -f "$edge_values" --set auth.mode=jwt_or_edge --set auth.defaultRole=user --set orchestrator.agentListener.enabled=true
config_of config.yaml "$cfg"
check "agent verify off: no verify key in the configuration, no volume of it" sh -c "! grep -q 'verify:' '$cfg' && ! grep -q 'agent-verify' '$out'"
# shellcheck disable=SC2086 # $verify_on is a list of --set words, split on purpose
render -f "$bff_values" -f "$edge_values" --set auth.mode=jwt_or_edge --set auth.defaultRole=user $verify_on
config_of config.yaml "$cfg"
check "agent verify: the URL is a file, the keys, the audience and the prefixes are written" cfg_all '^    verify:$' '^        url: \{ file: /run/secrets/agent-verify/url \}$' '^        - "KGqrXh_xrtPcJ_3nBd_TIJ9WeHGZ_E2yK9yi6A5SKLc"$' '^      audience: "http://another-agentic-orchestrator\.another-agentic-system\.svc:8082"$' '^      recordsPrefix: "edge:"$' '^      replayPrefix: "orchestrator:"$'
check "agent verify: the Redis URL is mounted from the named Secret, key url" sh -c "grep -Fq 'secretName: \"idp-redis\"' '$out' && grep -q 'mountPath: /run/secrets/agent-verify$' '$out'"
check "agent verify: no CA mounted without a ConfigMap" sh -c "! grep -q 'agent-verify-ca' '$out'"
# shellcheck disable=SC2086 # $verify_on is a list of --set words, split on purpose
render -f "$bff_values" -f "$edge_values" --set auth.mode=jwt_or_edge --set auth.defaultRole=user $verify_on --set orchestrator.agentListener.verify.caConfigMap.name=cluster-ca --set orchestrator.agentListener.verify.cluster=true --set orchestrator.agentListener.verify.audience=https://agents.example:8082
config_of config.yaml "$cfg"
check "agent verify: a CA ConfigMap is mounted and named, the cluster and the audience are the values'" cfg_all '^        cluster: true$' '^        caFile: "/run/secrets/agent-verify-ca/ca\.pem"$' '^      audience: "https://agents\.example:8082"$'
check "agent verify: a name is needed" fails renders -f "$bff_values" -f "$edge_values" --set auth.mode=jwt_or_edge --set auth.defaultRole=user --set orchestrator.agentListener.enabled=true --set orchestrator.agentListener.verify.enabled=true --set orchestrator.agentListener.verify.idpKeys[0]=KGqrXh_xrtPcJ_3nBd_TIJ9WeHGZ_E2yK9yi6A5SKLc
refused_says "orchestrator.agentListener.verify.redisUrlSecret.name and .key are required" "agent verify: no Secret named" -f "$bff_values" -f "$edge_values" --set auth.mode=jwt_or_edge --set auth.defaultRole=user --set orchestrator.agentListener.enabled=true --set orchestrator.agentListener.verify.enabled=true --set orchestrator.agentListener.verify.idpKeys[0]=KGqrXh_xrtPcJ_3nBd_TIJ9WeHGZ_E2yK9yi6A5SKLc
refused_says "orchestrator.agentListener.verify.idpKeys must be 1 to 4" "agent verify: no key" -f "$bff_values" -f "$edge_values" --set auth.mode=jwt_or_edge --set auth.defaultRole=user --set orchestrator.agentListener.enabled=true --set orchestrator.agentListener.verify.enabled=true --set orchestrator.agentListener.verify.redisUrlSecret.name=idp-redis
refused_says "each key is 32 bytes in base64url" "agent verify: a key of the wrong length" -f "$bff_values" -f "$edge_values" --set auth.mode=jwt_or_edge --set auth.defaultRole=user --set orchestrator.agentListener.enabled=true --set orchestrator.agentListener.verify.enabled=true --set orchestrator.agentListener.verify.redisUrlSecret.name=idp-redis --set orchestrator.agentListener.verify.idpKeys[0]=short
refused_says "orchestrator.agentListener.verify.enabled needs orchestrator.agentListener.enabled: true" "agent verify: without the agents' listener" -f "$bff_values" -f "$edge_values" --set auth.mode=jwt_or_edge --set auth.defaultRole=user --set orchestrator.agentListener.enabled=false --set 'orchestrator.surfaces={agui}' --set orchestrator.agentListener.verify.enabled=true
# shellcheck disable=SC2086 # $verify_on is a list of --set words, split on purpose
refused_says "orchestrator.agentListener.verify.caConfigMap.key must be a ConfigMap key" "agent verify: a CA key that is a path" -f "$bff_values" -f "$edge_values" --set auth.mode=jwt_or_edge --set auth.defaultRole=user $verify_on --set orchestrator.agentListener.verify.caConfigMap.name=cluster-ca --set orchestrator.agentListener.verify.caConfigMap.key=../ca.pem

render -f "$bff_values" -f "$edge_values" --set chat.enabled=true --set 'orchestrator.surfaces={agui}' --set orchestrator.agentListener.enabled=false
check "edge policy without the thread tools: no agent on the API port, and no agents' port" api_rule_lacks 'component: chat$|platform-agents'
check "edge policy without the thread tools: no rule for 8082" lacks 'port: 8082$'
refused_says "auth.mode jwt_or_edge needs networkPolicy.enabled: true" "edge policy: the NetworkPolicy off" -f "$bff_values" -f "$edge_values" --set networkPolicy.enabled=false
refused_says "auth.mode jwt_or_edge refuses networkPolicy.bff" "edge policy: a BFF on the stamp's port" -f "$bff_values" -f "$edge_values" --set-json 'networkPolicy.bff={"namespace":"bff","matchLabels":{"app":"bff"}}'
refused_says "needs networkPolicy.bff or networkPolicy.callers" "edge policy: no caller named" -f "$bff_values" -f "$edge_values" --set auth.mode=edge --set 'networkPolicy.callers=null'
refused_says "networkPolicy.callers[0] is also networkPolicy.agentCallers[0]" "edge policy: one pod both the edge and an agent" -f "$bff_values" -f "$edge_values" --set-json 'networkPolicy.agentCallers=[{"namespace":"platform-edge","matchLabels":{"app.kubernetes.io/controller":"main"}}]'

# ---- The agents' listener (ADR 0122): off by default, the thread tools on a port of their own when on ----------------------
render
config_of config.yaml "$cfg"
check "agents' listener off by default: no agents port anywhere" lacks 'name: agents$|port: 8082$|containerPort: 8082$'
check "agents' listener off by default: the config has no server.agentListener key" cfg_lacks '^  agentListener:$'
check "agents' listener off by default: the thread tools are on the API port" cfg_has '^  url: "http://another-agentic-orchestrator\.another-agentic-system\.svc:8080"$'
check "agents' listener off by default: the chat and the coder reach the API port, as before" api_rule_has 'app.kubernetes.io/component: chat' 
check "values.yaml: orchestrator.agentListener is off on port 8082 by default" sh -c "awk '/^  agentListener:/{i=1} i && /^    enabled:/{e=\$2} i && /^    port:/{print e, \$2; exit}' \"$chart/values.yaml\" | grep -qx 'false 8082'"
check "agents' listener off by default: the coder reaches the API port, as before" api_rule_has 'app.kubernetes.io/name: coder'
render --set orchestrator.agentListener.enabled=true --set browser.enabled=true
config_of config.yaml "$cfg"
check "agents' listener on: the config declares it on its port" cfg_all '^  agentListener:$' '^    listen: "0\.0\.0\.0:8082"$'
check "agents' listener on: the agents are told the agents' port, at its root" cfg_has '^  url: "http://another-agentic-orchestrator\.another-agentic-system\.svc:8082"$'
check "agents' listener on: the thread tools accept the agents' port as Host" cfg_all '^    - "another-agentic-orchestrator\.another-agentic-system\.svc:8082"$' '^    - "another-agentic-orchestrator\.another-agentic-system\.svc\.cluster\.local:8082"$'
check "agents' listener on: the orchestrator's Service carries the agents port" line_after "$out" '^    - name: agents$' 1 '^      port: 8082$'
check "agents' listener on: the container declares the port" line_after "$out" '^            - name: agents$' 1 '^              containerPort: 8082$'
check "agents' listener on: the API port's rule admits the edge" api_rule_has 'app.kubernetes.io/component: edge'
check "agents' listener on: the API port's rule admits no agent (chat, browser, coder)" api_rule_lacks 'component: chat|component: browser|app.kubernetes.io/name: coder'
check "agents' listener on: the agents' port's rule admits the chat, the browser and the coder" agent_rule_all 'app.kubernetes.io/component: chat' 'app.kubernetes.io/component: browser' 'app.kubernetes.io/name: coder' '^          port: 8082$' 
check "agents' listener on: the browser's egress to the orchestrator is the agents' port" dhas NetworkPolicy another-agentic-browser '^          port: 8082$'
render --set orchestrator.agentListener.enabled=true
check "agents' listener on: the Service and the policy are the golden's (tests/golden/agent-listener.yaml)" same_objects agent-listener.yaml
render --set orchestrator.agentListener.enabled=true --set orchestrator.agentListener.port=9100 -f "$bff_values" --set orchestrator.basePath=/chat
config_of config.yaml "$cfg"
check "agents' listener on another port with a base path: the agents' URL has the port and no base path" cfg_has '^  url: "http://another-agentic-orchestrator\.another-agentic-system\.svc:9100"$'
check "agents' listener on another port: the Service names it" line_after "$out" '^    - name: agents$' 1 '^      port: 9100$'
render --set orchestrator.agentListener.enabled=true --set 'networkPolicy.agentCallers[0].namespace=agents-ns' --set 'networkPolicy.agentCallers[0].matchLabels.app\.kubernetes\.io/component=agent'
check "agentCallers: an agent of another namespace is a peer of the agents' port" agent_rule_all 'kubernetes.io/metadata.name: "agents-ns"' 'app.kubernetes.io/component: agent$' 
refused_says "networkPolicy.orchestratorFrom is gone" "agents' listener: the key of before" --set 'networkPolicy.orchestratorFrom[0].matchLabels.app=x'
refused_says "orchestrator.agentListener.enabled needs the thread-tools surface" "agents' listener: without the thread tools" --set orchestrator.agentListener.enabled=true --set 'orchestrator.surfaces={agui}'
refused_says "orchestrator.agentListener.port must not be 8080" "agents' listener: on the API port" --set orchestrator.agentListener.enabled=true --set orchestrator.agentListener.port=8080
refused_says "orchestrator.agentListener.port must not be orchestrator.internal.port (8081)" "agents' listener: on the run routes' port" -f "$internal_values" --set orchestrator.agentListener.enabled=true --set orchestrator.agentListener.port=8081
refused_says "orchestrator.agentListener.port must be a port number from 1 to 65535" "agents' listener: a port that is not one" --set orchestrator.agentListener.enabled=true --set orchestrator.agentListener.port=70000
refused_says "orchestrator.agentListener.enabled must be true or false" "agents' listener: a switch that is text" --set-string orchestrator.agentListener.enabled=yes
refused_says "networkPolicy.agentCallers[0].matchLabels must name at least one label" "agentCallers: an empty selector" --set 'networkPolicy.agentCallers[0].namespace=x'
refused_says "networkPolicy.agentCallers[0].podSelector is not a setting" "agentCallers: a raw peer of before" --set 'networkPolicy.agentCallers[0].podSelector.matchLabels.app=x' --set 'networkPolicy.agentCallers[0].matchLabels.app=x'
refused_says "networkPolicy.agentCallers[0].namespace must be a Kubernetes namespace name" "agentCallers: a namespace that is not one" --set 'networkPolicy.agentCallers[0].namespace=Not_A_Namespace' --set 'networkPolicy.agentCallers[0].matchLabels.app=x'

render --set orchestrator.agentListener.enabled=true --set orchestrator.agentListener.tls.secretName=agent-listener-tls
config_of config.yaml "$cfg"
check "agents' listener with tls: the config names the certificate and the key" cfg_all '^    tls:$' '^      certFile: /run/secrets/agent-tls/tls\.crt$' '^      keyFile: /run/secrets/agent-tls/tls\.key$'
check "agents' listener with tls: the agents are told https, at the agents' port" cfg_has '^  url: "https://another-agentic-orchestrator\.another-agentic-system\.svc:8082"$'
check "agents' listener with tls: the pod mounts the Secret read-only" out_all 'secretName: "agent-listener-tls"' '^              mountPath: /run/secrets/agent-tls$'
render --set orchestrator.agentListener.enabled=true
config_of config.yaml "$cfg"
check "agents' listener without tls: no tls key, no mount, http as before" sh -c "! grep -Eq '^    tls:$' \"$cfg\" && ! grep -Eq 'agent-tls' \"$out\" && grep -Eq '^  url: \"http://another-agentic-orchestrator' \"$cfg\""
refused_says "orchestrator.agentListener.tls.secretName needs orchestrator.agentListener.enabled: true" "agents' listener: a certificate with no listener" --set orchestrator.agentListener.tls.secretName=agent-listener-tls
refused_says "orchestrator.agentListener.tls.secretName must be a text" "agents' listener: a certificate name that is not text" --set orchestrator.agentListener.enabled=true --set-json 'orchestrator.agentListener.tls.secretName=5'

rm -f "$out.objects"

# ---- The shipped values.yaml --------------------------------------------------------------------------------------------
check "values.yaml leaves the deployment's own values empty (host, issuer, model)" sh -c "
  grep -Eq '^host: \"\"$' '$chart/values.yaml' && grep -Eq '^  issuer: \"\"$' '$chart/values.yaml' && grep -Eq '^  baseUrl: \"\"$' '$chart/values.yaml'"
check "values.yaml has no value that looks like a secret" sh -c "! grep -Eq '(ghp_|github_pat_|sk-[A-Za-z0-9]{8}|-----BEGIN|AKIA[0-9A-Z]{16})' '$chart/values.yaml'"
check "values.yaml has no latest tag" sh -c "! grep -Eq 'tag: \"?latest' '$chart/values.yaml'"

# ---- Signing clients, public origin, client floor (ADR 0087, docs/api/client-version.md) ------------------------------------
# Off by default: the render has none of the three keys. With the values, each is written once under its section, as the
# orchestrator reads it (`auth.signingClients`, `server.publicOrigin`, `server.minClientVersion`). A list of clients with no origin
# is refused by the render, as the orchestrator refuses to start.
signing_values="$chart/tests/signing.values.yaml"
render
config_of config.yaml "$cfg"
check "signing: off by default, no signingClients, publicOrigin or minClientVersion key" cfg_lacks 'signingClients|publicOrigin:|minClientVersion'
render -f "$signing_values"
config_of config.yaml "$cfg"
check "signing: server.publicOrigin and minClientVersion are written, quoted" cfg_all '^  publicOrigin: "https://api\.another\.camer\.digital"$' '^  minClientVersion: "4\.0\.0"$'
check "signing: auth.signingClients lists phone, desktop and web in order" sh -c "awk '/^  signingClients:\$/{f=1;next} f&&/^    - /{printf \"%s\", \$0; next} f{exit}' '$cfg' | grep -Fqx '    - \"phone\"    - \"desktop\"    - \"web\"'"
check "signing: the keys are under their own sections" sh -c "awk '/^[a-z]/{s=\$0} /publicOrigin:|minClientVersion:/{print s}' '$cfg' | grep -vqx 'server:' && exit 1; awk '/^[a-z]/{s=\$0} /signingClients:/{print s}' '$cfg' | grep -qx 'auth:'"
check "signing: an origin with no client is written alone" sh -c "helm template x '$chart' --namespace x -f '$base' --set server.publicOrigin=https://api.example.com | grep -q 'publicOrigin: \"https://api.example.com\"'"
refused_says "auth.signingClients needs server.publicOrigin" "signing: clients without an origin" --set 'auth.signingClients={phone}'
refused_says "server.publicOrigin must be an https origin in its normal form" "signing: an origin with a trailing slash" --set server.publicOrigin=https://api.example.com/
refused_says "server.publicOrigin must be an https origin in its normal form" "signing: an http origin" --set server.publicOrigin=http://api.example.com
refused_says "server.minClientVersion must be one to four dotted numbers" "signing: a version that is not dotted numbers" --set-string server.minClientVersion=v4
refused_says "lists a client more than once" "signing: a client twice" --set server.publicOrigin=https://api.example.com --set 'auth.signingClients={phone,phone}'

# ---- Follow roles (`auth.followRoles.maxAgeHours`) -----------------------------------------------------------------------------
# Off by default: the render has no `followRoles` key and the orchestrator's own 168 hours apply. With a value it is written once,
# under `auth`, as a whole number. A value outside 1 to 720, one that is not a whole number and `auth.mode: edge` are refused.
render
config_of config.yaml "$cfg"
check "followRoles: off by default, no followRoles key" cfg_lacks 'followRoles|maxAgeHours'
render --set auth.followRoles.maxAgeHours=48
config_of config.yaml "$cfg"
check "followRoles: maxAgeHours is written under auth as a number" sh -c "awk '/^[a-z]/{s=\$0} /^  followRoles:\$/{print s}' '$cfg' | grep -qx 'auth:' && grep -Fqx '    maxAgeHours: 48' '$cfg'"
render --set auth.followRoles.maxAgeHours=720
config_of config.yaml "$cfg"
check "followRoles: the top of the range, 720, is written" cfg_has '^    maxAgeHours: 720$'
refused_says "must be 1 to 720 hours" "followRoles: 721 hours" --set auth.followRoles.maxAgeHours=721
refused_says "must be null or a whole number of hours" "followRoles: zero hours" --set auth.followRoles.maxAgeHours=0
refused_says "must be null or a whole number of hours" "followRoles: a fraction" --set auth.followRoles.maxAgeHours=1.5
refused_says "must be null or a whole number of hours" "followRoles: text" --set-string auth.followRoles.maxAgeHours=soon
refused_says "auth.followRoles needs a mode that reads tokens" "followRoles: with auth.mode edge" -f "$bff_values" -f "$chart/tests/edge-stamp.values.yaml" --set auth.mode=edge --set orchestrator.agentListener.enabled=true --set auth.defaultRole=user --set auth.followRoles.maxAgeHours=24

# ---- The web behind an external edge (`web.apiOrigin`, tests/web-external-edge.values.yaml) -----------------------------
# This chart's edge off, its web on at its own host, the API at another origin whose edge checks the person's DPoP-bound token and
# stamps the request (`auth.mode: jwt_or_edge`). The web serves the API's origin in /config.json, may connect to it, and admits the
# deployment's gateway alone; the orchestrator is told the origin the page's proofs are made for.
ext_values="$chart/tests/web-external-edge.values.yaml"
ext="-f $bff_values -f $edge_values -f $ext_values"
web_policy() { doc NetworkPolicy another-agentic-web; }
render
check "external edge off (default): no web configuration ConfigMap and no /config.json mount" sh -c "! grep -q 'another-agentic-web-config' '$out' && ! grep -q '/srv/config.json' '$out'"
check "values.yaml: web.apiOrigin and networkPolicy.webCallers are empty by default" sh -c "grep -qx '  apiOrigin: \"\"' '$chart/values.yaml' && grep -qx '  webCallers: \[\]' '$chart/values.yaml'"
# shellcheck disable=SC2086 # $ext is a list of -f words, split on purpose
render $ext
config_of config.yaml "$cfg"
check "external edge: the web, its Service and its policy render; this chart's edge, oauth2-proxy and Ingress do not" sh -c "
  grep -q '^  name: another-agentic-web\$' '$out' && ! grep -q 'another-agentic-edge' '$out' && ! grep -q 'another-agentic-oauth2-proxy' '$out' && ! grep -q '^kind: Ingress\$' '$out'"
check "external edge: /config.json names the API origin, the issuer, the web's client and scope, and the redirect sign-in, nothing else" dhas ConfigMap another-agentic-web-config '^    \{"apiOrigin":"https://api\.example\.org","clientId":"another-agentic-web","issuer":"https://auth\.example\.org/realms/example","scope":"openid email profile offline_access","signIn":"redirect"\}$'
check "external edge: the web mounts it over the image's /config.json" dhas Deployment another-agentic-web '^              mountPath: /srv/config.json$'
check "external edge: ... from the ConfigMap another-agentic-web-config" dhas Deployment another-agentic-web '^            name: another-agentic-web-config$'
check "external edge: ... and a new value rolls the pods (checksum/config)" dhas Deployment another-agentic-web 'checksum/config: [0-9a-f]{64}$'
check "external edge: the web may connect to the issuer's origin and the API's, nothing else" dhas Deployment another-agentic-web '^              value: "https://auth\.example\.org https://api\.example\.org"$'
check "external edge: the orchestrator verifies no DPoP proof itself (no auth.dpop, no auth.browser): the external edge does" cfg_lacks '^  (dpop|browser):'
check "external edge: the stamp of the platform's edge is read (jwt_or_edge)" cfg_has '^  mode: jwt_or_edge$'
check "external edge: the page's own host is the public URL" cfg_has '^    publicUrl: "https://chat\.example\.org"$|^  publicUrl: "https://chat\.example\.org"$'
check "external edge: the web's policy admits the gateway's namespace" dhas NetworkPolicy another-agentic-web 'kubernetes.io/metadata.name: "gateway-system"'
check "external edge: ... and the labels of its pods" dhas NetworkPolicy another-agentic-web 'gateway.envoyproxy.io/owning-gateway-name: example$'
check "external edge: ... on the web's port" dhas NetworkPolicy another-agentic-web '^          port: 3000$'
check "external edge: ... and nothing else: no empty from, no other peer" test "$(web_policy | grep -Ec '^        - (namespaceSelector|podSelector|ipBlock):')" -eq 1
check "external edge: the orchestrator's API port still admits the platform's edge alone" api_rule_lacks 'gateway-system'
refused_says "web.apiOrigin needs edge.enabled: false" "external edge: with this chart's edge on" --set auth.browser.enabled=true --set web.apiOrigin=https://api.example.org
# shellcheck disable=SC2086
refused_says "web.apiOrigin needs auth.browser.enabled: true" "external edge: without tokens in the browser" $ext --set auth.browser.enabled=false
# shellcheck disable=SC2086
refused_says "web.apiOrigin needs auth.mode jwt_or_edge or edge, got jwt" "external edge: a token mode, where the orchestrator would verify the proofs" $ext --set auth.mode=jwt
# shellcheck disable=SC2086
check "external edge: several orchestrator processes are fine (the edge claims each proof once, in its store)" renders $ext --set orchestrator.replicas=2 --set orchestrator.artifacts.store=s3 --set orchestrator.artifacts.s3.bucket=artifacts --set orchestrator.artifacts.s3.region=eu-1 --set orchestrator.artifacts.s3.endpoint=https://s3.example.org
refused_says "needs auth.browser.enabled: false (or web.apiOrigin" "browser on: several orchestrator processes, which would each accept a replayed proof" --set auth.browser.enabled=true --set orchestrator.replicas=2 --set orchestrator.artifacts.store=s3 --set orchestrator.artifacts.s3.bucket=artifacts --set orchestrator.artifacts.s3.region=eu-1 --set orchestrator.artifacts.s3.endpoint=https://s3.example.org
# shellcheck disable=SC2086
refused_says "web.apiOrigin needs web.enabled: true" "external edge: with the web off" $ext --set web.enabled=false
# shellcheck disable=SC2086
refused_says "web.apiOrigin must be an https origin in its normal form" "external edge: an http origin" $ext --set web.apiOrigin=http://api.example.org
# shellcheck disable=SC2086
refused_says "web.apiOrigin must be an https origin in its normal form" "external edge: an origin with a path" $ext --set web.apiOrigin=https://api.example.org/rpc
# shellcheck disable=SC2086
refused_says "web.apiOrigin must be an https origin in its normal form" "external edge: a second origin in the value (it goes into the policy header)" $ext --set 'web.apiOrigin=https://api.example.org https://evil.example'
# shellcheck disable=SC2086
refused_says "names https's default port" "external edge: the default port" $ext --set web.apiOrigin=https://api.example.org:443
# shellcheck disable=SC2086
refused_says "web.apiOrigin with networkPolicy.enabled needs networkPolicy.webCallers" "external edge: no caller of the web named" $ext --set 'networkPolicy.webCallers=null'
# shellcheck disable=SC2086
refused_says "networkPolicy.webCallers[0].matchLabels must be a map of labels" "external edge: a caller of the web with no pod labels" $ext --set-json 'networkPolicy.webCallers=[{"namespace":"gateway-system"}]'
# shellcheck disable=SC2086
refused_says "networkPolicy.webCallers[0].namespace must be a Kubernetes namespace name" "external edge: a caller of the web with no namespace" $ext --set-json 'networkPolicy.webCallers=[{"matchLabels":{"app":"gw"}}]'
refused_says "networkPolicy.webCallers needs web.apiOrigin" "external edge: callers of the web without it" --set-json 'networkPolicy.webCallers=[{"namespace":"gateway-system","matchLabels":{"app":"gw"}}]'
refused_says "edge.enabled: false needs auth.browser.enabled: false, or web.apiOrigin" "external edge: tokens in the browser with the edge off and no API origin" -f "$bff_values" --set web.enabled=true --set auth.browser.enabled=true
# The web on with this chart's edge off and no caller of it: its policy admits nothing (`ingress: []`), never every source.
render -f "$bff_values" --set web.enabled=true
check "web with the edge off and no web.apiOrigin: the web's policy admits no pod (ingress: [])" dhas NetworkPolicy another-agentic-web '^  ingress: \[\]$'
check "web with the edge off and no web.apiOrigin: ... and has no rule with an empty from" dlacks NetworkPolicy another-agentic-web 'from:'

# ---- The GitHub link (ADR 0064, Q188.1): `orchestrator.links.github`, off by default ---------------------------------------------------
lg_values="$chart/tests/links-github.values.yaml"
lg_multi="$s3args --set orchestrator.artifacts.s3.bucket=agentic-files --set orchestrator.replicas=2 --set auth.browser.enabled=false"
render
cp "$out" "$out.lg-off"
config_of config.yaml "$cfg"
check "links off (default): no links key, no property, file or mount of it anywhere in the render" sh -c "! grep -Eq 'links-github|^links:|leaseRateLimit' '$out' && ! grep -Eq 'github_app' '$out'"
check "values.yaml: orchestrator.links.github.enabled is false by default" sh -c "awk '/^  links:/{m=1} m && /^      enabled:/{print \$2; exit}' '$chart/values.yaml' | grep -qx false"
render -f "$lg_values"
config_of config.yaml "$cfg"
check "links on, one replica: client id, secret as a { file } reference, redirect address, backend memory" cfg_all '^links:$' '^    clientId: "Iv1.example"$' '^    clientSecret: \{ file: /run/secrets/orchestrator/links-github-client-secret \}$' '^      - "https://app.example.org/link/github"$' '^      backend: memory$'
check "links on: no URL, number or redis key is written while unset (the orchestrator's defaults stand)" cfg_lacks '^    (webUrl|apiUrl|leaseTtlSecs|leaseRenewMaxSecs|leaseRatePerMinute):|redis:'
check "links on: every secret key of the configuration is still a reference" test -z "$(plain_secret_in_config)"
doc ExternalSecret another-agentic-orchestrator > "$sec"
check "links on: the client secret is read from its AWS property as a file of the orchestrator's Secret" sec_all '^    - secretKey: links-github-client-secret$' '^        property: github_app_client_secret$'
doc Deployment another-agentic-orchestrator > "$sec"
check "links on: the orchestrator mounts it as a file" sec_all '^              - key: links-github-client-secret$' '^                path: links-github-client-secret$'
check "links on: no secret-named environment variable has a literal value" fails literal_secret_env
# shellcheck disable=SC2086
render -f "$lg_values" $lg_multi
config_of config.yaml "$cfg"
check "links on, two replicas: the backend is postgres" cfg_has '^      backend: postgres$'
check "links on, two replicas: no redis key" cfg_lacks 'redis:'
# shellcheck disable=SC2086
renders -f "$lg_values" $lg_multi --set orchestrator.links.github.leaseRateLimit.backend=memory && { echo "FAIL refused: links on, two replicas, backend set to memory"; fail=1; } || echo "ok   refused: links on, two replicas, backend set to memory"
# shellcheck disable=SC2086
refused_says "backend memory needs orchestrator.replicas 1" "links on, two replicas, backend memory: the message says why" -f "$lg_values" $lg_multi --set orchestrator.links.github.leaseRateLimit.backend=memory
render -f "$lg_values" --set orchestrator.links.github.leaseRateLimit.backend=postgres
config_of config.yaml "$cfg"
check "links on, one replica, backend set to postgres: the value wins" cfg_has '^      backend: postgres$'
render -f "$lg_values" --set orchestrator.links.github.leaseRateLimit.backend=redis --set orchestrator.links.github.leaseRateLimit.redis.urlProperty=lease_redis_url --set orchestrator.links.github.leaseRateLimit.redis.prefix='lease:' --set orchestrator.links.github.leaseRateLimit.redis.cluster=true
config_of config.yaml "$cfg"
check "links on, redis: the URL is a { file } reference, with cluster and prefix" cfg_all '^      backend: redis$' '^        url: \{ file: /run/secrets/orchestrator/links-github-lease-redis-url \}$' '^        cluster: true$' '^        prefix: "lease:"$'
doc ExternalSecret another-agentic-orchestrator > "$sec"
check "links on, redis: the URL is read from its AWS property" sec_all '^    - secretKey: links-github-lease-redis-url$' '^        property: lease_redis_url$'
render -f "$lg_values" --set orchestrator.links.github.webUrl=https://ghe.example.org --set orchestrator.links.github.apiUrl=https://ghe.example.org/api/v3 --set orchestrator.links.github.leaseTtlSecs=900 --set orchestrator.links.github.leaseRenewMaxSecs=0 --set orchestrator.links.github.leaseRatePerMinute=60 --set-json 'orchestrator.links.github.redirectUris=["https://a.example.org/x","http://127.0.0.1:4455/cb","http://[::1]:4455/cb"]'
config_of config.yaml "$cfg"
check "links on, every key set: the URLs and numbers are written as given" cfg_all '^    webUrl: "https://ghe.example.org"$' '^    apiUrl: "https://ghe.example.org/api/v3"$' '^    leaseTtlSecs: 900$' '^    leaseRenewMaxSecs: 0$' '^    leaseRatePerMinute: 60$' '^      - "http://127.0.0.1:4455/cb"$' '^      - "http://\[::1\]:4455/cb"$'
render
check "links: turning it off again gives back the default render, byte for byte" cmp -s "$out" "$out.lg-off"
rm -f "$out.lg-off"
refused "links on without the secrets section" --set orchestrator.links.github.enabled=true --set orchestrator.links.github.clientId=x --set orchestrator.links.github.clientSecretProperty=p --set-json 'orchestrator.links.github.redirectUris=["https://a.example.org/x"]'
refused "links.github.enabled as a string" -f "$lg_values" --set-string orchestrator.links.github.enabled=true
refused "links with no client id" -f "$lg_values" --set orchestrator.links.github.clientId=
refused "links with a client id that has a space" -f "$lg_values" --set 'orchestrator.links.github.clientId=a b'
refused "links with no client secret property" -f "$lg_values" --set orchestrator.links.github.clientSecretProperty=
check "links with ExternalSecrets off needs no property name" renders -f "$lg_values" --set externalSecrets.enabled=false --set orchestrator.links.github.clientSecretProperty=
refused "links with no redirect address" -f "$lg_values" --set-json 'orchestrator.links.github.redirectUris=[]'
refused "links with nine redirect addresses" -f "$lg_values" --set-json "orchestrator.links.github.redirectUris=[$(for n in 1 2 3 4 5 6 7 8 9; do printf '"https://a.example.org/%s",' "$n"; done | sed 's/,$//')]"
refused "links with a plain http redirect address" -f "$lg_values" --set-json 'orchestrator.links.github.redirectUris=["http://app.example.org/x"]'
refused "links with a loopback redirect address and no port" -f "$lg_values" --set-json 'orchestrator.links.github.redirectUris=["http://127.0.0.1/x"]'
refused "links with a redirect address that has a fragment" -f "$lg_values" --set-json 'orchestrator.links.github.redirectUris=["https://a.example.org/x#f"]'
refused "links with a redirect address that has credentials" -f "$lg_values" --set-json 'orchestrator.links.github.redirectUris=["https://u:p@a.example.org/x"]'
refused "links with a redirect address listed twice" -f "$lg_values" --set-json 'orchestrator.links.github.redirectUris=["https://a.example.org/x","https://a.example.org/x"]'
refused "links with a web URL with a trailing slash" -f "$lg_values" --set orchestrator.links.github.webUrl=https://ghe.example.org/
refused "links with an API URL that is not http or https" -f "$lg_values" --set orchestrator.links.github.apiUrl=ftp://ghe.example.org
refused "links with a web URL that has a query" -f "$lg_values" --set 'orchestrator.links.github.webUrl=https://ghe.example.org?a=b'
refused "links with a lease lifetime under 60" -f "$lg_values" --set orchestrator.links.github.leaseTtlSecs=59
refused "links with a lease lifetime over 3600" -f "$lg_values" --set orchestrator.links.github.leaseTtlSecs=3601
refused "links with a renewal window over 86400" -f "$lg_values" --set orchestrator.links.github.leaseRenewMaxSecs=86401
refused "links with a lease rate of 0" -f "$lg_values" --set orchestrator.links.github.leaseRatePerMinute=0
refused "links with a lease rate over 600" -f "$lg_values" --set orchestrator.links.github.leaseRatePerMinute=601
refused "links with a lease rate that is not whole" -f "$lg_values" --set orchestrator.links.github.leaseRatePerMinute=1.5
refused "links with a backend that is not memory, postgres or redis" -f "$lg_values" --set orchestrator.links.github.leaseRateLimit.backend=etcd
refused "links with backend redis and no URL property" -f "$lg_values" --set orchestrator.links.github.leaseRateLimit.backend=redis
refused "links with a redis URL property and a backend that is not redis" -f "$lg_values" --set orchestrator.links.github.leaseRateLimit.redis.urlProperty=p
refused "links with a redis prefix that has a space" -f "$lg_values" --set orchestrator.links.github.leaseRateLimit.backend=redis --set orchestrator.links.github.leaseRateLimit.redis.urlProperty=p --set 'orchestrator.links.github.leaseRateLimit.redis.prefix=a b'

# ---- The lease Redis CA and the `person` section (Q195) --------------------------------------------------------------------
lg_redis="--set orchestrator.links.github.leaseRateLimit.backend=redis --set orchestrator.links.github.leaseRateLimit.redis.urlProperty=lease_redis_url"
render -f "$lg_values"
check "lease Redis CA off: no volume or mount of it" lacks 'lease-redis-ca'
# shellcheck disable=SC2086
render -f "$lg_values" $lg_redis --set orchestrator.links.github.leaseRateLimit.redis.caConfigMap.name=redis-ca
config_of config.yaml "$cfg"
check "lease Redis CA on: caFile in the redis section, from the mounted ConfigMap key" cfg_all '^        caFile: "/run/secrets/lease-redis-ca/ca.pem"$'
doc Deployment another-agentic-orchestrator > "$sec"
check "lease Redis CA on: the ConfigMap is mounted read-only at that directory" sec_all '^            - name: lease-redis-ca$' '^              mountPath: /run/secrets/lease-redis-ca$' '^            name: "redis-ca"$' '^              - key: "ca.pem"$'
# shellcheck disable=SC2086
render -f "$lg_values" $lg_redis
config_of config.yaml "$cfg"
check "lease Redis CA unset with redis: no caFile" cfg_lacks 'caFile'
refused "lease Redis CA with a backend that is not redis" -f "$lg_values" --set orchestrator.links.github.leaseRateLimit.backend=postgres --set orchestrator.links.github.leaseRateLimit.redis.caConfigMap.name=redis-ca
# shellcheck disable=SC2086
refused "lease Redis CA with a bad ConfigMap name" -f "$lg_values" $lg_redis --set 'orchestrator.links.github.leaseRateLimit.redis.caConfigMap.name=Bad Name'
# shellcheck disable=SC2086
refused "lease Redis CA with a key that has a slash" -f "$lg_values" $lg_redis --set orchestrator.links.github.leaseRateLimit.redis.caConfigMap.name=redis-ca --set orchestrator.links.github.leaseRateLimit.redis.caConfigMap.key=a/b

person_values="$chart/tests/person.values.yaml"
render
cp "$out" "$out.person-off"
check "person off (default): no person key, property, file or mount of it" sh -c "! grep -Eq 'person-(subject|signing|lease)|^person:' '$out'"
check "values.yaml: orchestrator.person.enabled is false by default" sh -c "awk '/^  person:/{m=1} m && /^    enabled:/{print \$2; exit}' '$chart/values.yaml' | grep -qx false"
render -f "$lg_values" -f "$person_values"
config_of config.yaml "$cfg"
check "person on: issuer is the thread-tools URL, the subject key and each signing key are { file } references" cfg_all '^person:$' '^  issuer: "http://another-agentic-orchestrator\.another-agentic-system\.svc:8080"$' '^  subjectKey: \{ file: /run/secrets/orchestrator/person-subject-key \}$' '^    current: "k1"$' '^        key: \{ file: /run/secrets/orchestrator/person-signing-k1 \}$' '^        key: \{ file: /run/secrets/orchestrator/person-signing-k0 \}$'
check "person on: the agent's claims and lease key file; an agent with neither is an empty map" cfg_all '^    "coder":$' '^        - "github"$' '^      leaseKey: \{ file: /run/secrets/orchestrator/person-lease-coder \}$' '^    "chat": \{\}$'
check "person on: no assertionTtlSecs while unset" cfg_lacks 'assertionTtlSecs'
check "person on: every secret key of the configuration is still a reference" test -z "$(plain_secret_in_config)"
doc ExternalSecret another-agentic-orchestrator > "$sec"
check "person on: each key is read from its AWS property" sec_all '^    - secretKey: person-subject-key$' '^        property: person_subject_key$' '^    - secretKey: person-signing-k1$' '^        property: person_signing_k1$' '^    - secretKey: person-signing-k0$' '^    - secretKey: person-lease-coder$' '^        property: person_lease_coder$'
doc Deployment another-agentic-orchestrator > "$sec"
check "person on: the orchestrator mounts each key as a file" sec_all '^              - key: person-subject-key$' '^              - key: person-signing-k1$' '^              - key: person-lease-coder$'
check "person on: no secret-named environment variable has a literal value" fails literal_secret_env
render -f "$lg_values" -f "$person_values" --set orchestrator.person.issuer=https://beacon.example.org --set orchestrator.person.assertionTtlSecs=600
config_of config.yaml "$cfg"
check "person on, issuer and lifetime set: written as given" cfg_all '^  issuer: "https://beacon.example.org"$' '^  assertionTtlSecs: 600$'
render
check "person: turning it off again gives back the default render, byte for byte" cmp -s "$out" "$out.person-off"
rm -f "$out.person-off"
refused "person on without the subject key property" -f "$lg_values" -f "$person_values" --set orchestrator.person.subjectKeyProperty=
refused "person on without ExternalSecrets" -f "$lg_values" -f "$person_values" --set externalSecrets.enabled=false
refused "person.enabled as a string" -f "$lg_values" -f "$person_values" --set-string orchestrator.person.enabled=true
refused "person with no signing key" -f "$lg_values" -f "$person_values" --set-json 'orchestrator.person.signing.keys=[]' --set orchestrator.person.signing.current=k1
refused "person with a current key that is not listed" -f "$lg_values" -f "$person_values" --set orchestrator.person.signing.current=nope
refused "person with a signing key id listed twice" -f "$lg_values" -f "$person_values" --set-json 'orchestrator.person.signing.keys=[{"id":"k1","property":"a"},{"id":"k1","property":"b"}]'
refused "person with a signing key id that has a space" -f "$lg_values" -f "$person_values" --set-json 'orchestrator.person.signing.keys=[{"id":"k 1","property":"a"}]' --set 'orchestrator.person.signing.current=k 1'
refused "person with a signing key and no property" -f "$lg_values" -f "$person_values" --set-json 'orchestrator.person.signing.keys=[{"id":"k1"}]'
refused "person with a lifetime under 60" -f "$lg_values" -f "$person_values" --set orchestrator.person.assertionTtlSecs=59
refused "person with an issuer with a trailing slash" -f "$lg_values" -f "$person_values" --set orchestrator.person.issuer=https://beacon.example.org/
refused "person with a claim that is not github" -f "$lg_values" -f "$person_values" --set-json 'orchestrator.person.agents.coder.claims=["email"]'
refused "person with a claim listed twice" -f "$lg_values" -f "$person_values" --set-json 'orchestrator.person.agents.coder.claims=["github","github"]'
refused "person naming an agent that is not one of the chart's agents (Q204)" -f "$lg_values" -f "$person_values" --set-json 'orchestrator.person.agents={"ghost":{}}'
refused_says "is not one of the chart's agents (coder, chat)" "person naming an unknown agent: the message names the agent ids" -f "$lg_values" -f "$person_values" --set-json 'orchestrator.person.agents={"ghost":{}}'
refused "person with a lease key and no links.github" -f "$person_values" --set orchestrator.userSecrets.enabled=true

# ---- The Platform API under /v1 (ADR 0045: `web.platformApiUrl`, `edge.platformApiUpstream`) -----------------------------
# Off by default. On, the edge sends `/v1/*` on the app's own host to the Platform API's Service behind the sign-in of `/rpc`, and the web's
# /config.json names that host; nothing else of the platform is reachable.
pf_url="--set web.platformApiUrl=https://agentic.servers.segning.pro"
pf_up="--set edge.platformApiUpstream=aap-operator-api.platform.svc:8080"
pf="$pf_url $pf_up"
# shellcheck disable=SC2016 # a regular expression of the Caddyfile, not a shell expansion
pf_refusal=$(printf '\t@platformRefused {\n\t\tpath /v1/*\n\t\tnot vars_regexp {http.request.orig_uri} `^/v1(/[A-Za-z0-9_~-][A-Za-z0-9._~-]*)+(\\?.*)?$`\n\t}')
# pf_block <matcher>: the block has the upstream, keeps the body limit of /rpc and drops the identity header and the cookie.
pf_block() {
  in_block "$1" 'aap-operator-api.platform.svc:8080' && in_block "$1" 'request_buffers 8MiB' && in_block "$1" 'flush_interval -1' &&
    in_block "$1" 'header_up -X-Auth-Request-Email' && in_block "$1" 'header_up -Cookie'
}
pf_refuses() {
  [ "$(caddyfile | awk '$0 == "\t@platformRefused {" { on = 1 } on { print } on && $0 == "\t}" { exit }')" = "$pf_refusal" ] &&
    in_block @platformRefused 'respond "not found" 404'
}
pf_only() { [ "$(caddyfile | grep -c 'aap-operator-api')" -eq "$1" ]; }
render
check "platform API off (default): both values are empty" sh -c "grep -qx '  platformApiUrl: \"\"' '$chart/values.yaml' && grep -qx '  platformApiUpstream: \"\"' '$chart/values.yaml'"
check "platform API off (default): no /v1 route and no platformApiUrl anywhere" lacks '(/v1[/ *]|platformApiUrl|@platform)'
# shellcheck disable=SC2086 # $pf is a list of --set words, split on purpose
render $pf
check "platform API on: the /v1 handle is behind forward_auth" in_block '/v1/*' 'forward_auth another-agentic-oauth2-proxy:4180'
check "platform API on: ... copying Authorization from it" in_block '/v1/*' 'copy_headers Authorization'
check "platform API on: ... to the platform, with /rpc's buffering, without the identity header and the session cookie" pf_block '/v1/*'
check "platform API on: a raw target that is not plain /v1 segments is refused (dot segments, encodings, doubled slashes)" pf_refuses
check "platform API on: the platform is named by the /v1 handle alone" pf_only 1
check "platform API on, cookie mode: no DPoP route for /v1" sh -c "! grep -q '@platformDpop' '$out'"
check "platform API on: /config.json names the app's own host, nothing else" dhas ConfigMap another-agentic-web-config '^    \{"platformApiUrl":"https://agentic\.servers\.segning\.pro"\}$'
check "platform API on: the web mounts it and restarts when it changes" sh -c "grep -q 'mountPath: /srv/config.json' '$out' && grep -q '^        checksum/config: ' '$out'"
check "platform API on: the web's content security policy is not widened" lacks 'WEB_CSP_CONNECT_SRC'
# shellcheck disable=SC2086
render $pf --set auth.browser.enabled=true
check "platform API on, tokens in the browser: a DPoP request goes straight to the platform, which verifies it" pf_block @platformDpop
check "platform API on, tokens in the browser: ... keeping Authorization, asking oauth2-proxy nothing" not_in_block @platformDpop '(header_up -Authorization|header_up -DPoP|forward_auth|oauth2-proxy)'
check "platform API on, tokens in the browser: ... only under /v1, only for the DPoP scheme" matcher_is @platformDpop 'path /v1/*' 'header Authorization "DPoP *"'
check "platform API on, tokens in the browser: any other /v1 request is still behind forward_auth" in_block '/v1/*' 'forward_auth another-agentic-oauth2-proxy:4180'
check "platform API on, tokens in the browser: the raw target is still checked, before the DPoP route" sh -c "awk '/handle @platformRefused/ { r = NR } /handle @platformDpop/ { d = NR } END { exit !(r && d && r < d) }' '$out'"
check "platform API on, tokens in the browser: the platform is named by the two /v1 handles alone" pf_only 2
# shellcheck disable=SC2086
render $ext --set web.platformApiUrl=https://api.example.org
check "platform API behind an external edge: /config.json names it beside the API origin, and that edge routes /v1" dhas ConfigMap another-agentic-web-config '^    \{"apiOrigin":"https://api\.example\.org",.*"platformApiUrl":"https://api\.example\.org",.*\}$'
check "platform API behind an external edge: this chart renders no route to the platform" sh -c "! grep -q 'another-agentic-edge' '$out'"

pf_bad() { d=$1; msg=$2; shift 2; refused_says "$msg" "platform API: $d" "$@"; }
# shellcheck disable=SC2086 # $pf_url, $pf_up and $ext are lists of helm words, split on purpose
{
pf_bad "an address without an upstream" "web.platformApiUrl needs edge.platformApiUpstream" $pf_url
pf_bad "an upstream without an address" "edge.platformApiUpstream needs web.platformApiUrl" $pf_up
pf_bad "another host than the app's" "web.platformApiUrl must be https://agentic.servers.segning.pro" $pf_up --set web.platformApiUrl=https://platform.example.org
pf_bad "an http address" "web.platformApiUrl must be https://agentic.servers.segning.pro" $pf_up --set web.platformApiUrl=http://agentic.servers.segning.pro
pf_bad "an address with /v1" "web.platformApiUrl must be https://agentic.servers.segning.pro" $pf_up --set web.platformApiUrl=https://agentic.servers.segning.pro/v1
pf_bad "an upstream with a scheme" "edge.platformApiUpstream must be a Service of this cluster" $pf_url --set edge.platformApiUpstream=http://aap-operator-api.platform.svc:8080
pf_bad "an upstream outside the cluster, which would carry tokens in the clear" "edge.platformApiUpstream must be a Service of this cluster" $pf_url --set edge.platformApiUpstream=platform.example.org:8080
pf_bad "an upstream without a port" "edge.platformApiUpstream must be a Service of this cluster" $pf_url --set edge.platformApiUpstream=aap-operator-api.platform.svc
pf_bad "a port no socket has" "edge.platformApiUpstream must be a Service of this cluster" $pf_url --set edge.platformApiUpstream=aap-operator-api.platform.svc:70000
pf_bad "a second Caddy word in the upstream" "edge.platformApiUpstream must be a Service of this cluster" $pf_url --set 'edge.platformApiUpstream=a:80 b:80'
pf_bad "a second line in the upstream" "edge.platformApiUpstream must be a Service of this cluster" $pf_url --set-json 'edge.platformApiUpstream="a:80\n}"'
pf_bad "an address that is not a string" "web.platformApiUrl must be a string" $pf_up --set web.platformApiUrl=true
pf_bad "with the web off" "web.platformApiUrl needs web.enabled: true" -f "$bff_values" --set web.platformApiUrl=https://agentic.servers.segning.pro
pf_bad "with the edge off and no external edge" "web.platformApiUrl with edge.enabled: false needs web.apiOrigin" -f "$bff_values" --set web.enabled=true --set web.platformApiUrl=https://agentic.servers.segning.pro
pf_bad "an upstream with the edge off" "edge.platformApiUpstream needs edge.enabled: true" $ext --set web.platformApiUrl=https://api.example.org $pf_up
pf_bad "behind an external edge, another origin than the API's" "web.platformApiUrl must be web.apiOrigin" $ext --set web.platformApiUrl=https://platform.example.org
}

# ---- The configuration the binary accepts (ANR-959) ---------------------------------------------------------------------
# What the chart renders is a file the orchestrator loads: `cargo xtask chart config-check` writes it out with the
# Secret volume's files replaced by dummies and runs `--check`. It needs a binary, which this script
# does not build (deploy.yml has no Rust toolchain): without ORCH_BIN it is skipped, and the
# Orchestrator workflow runs it with one.
if [ -n "${ORCH_BIN:-}" ]; then
  check "the rendered configuration passes the binary's --check" sh -c "cd \"$repo\" && cargo xtask chart config-check"
else
  echo "skip  ORCH_BIN is not set: the rendered configuration was not checked by the binary"
fi

if [ "$fail" -eq 0 ]; then echo "render checks passed"; else echo "render checks FAILED"; exit 1; fi
