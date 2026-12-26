{{/*
Value checks that must stop a render, not surface as a broken rollout or, worse, a quietly open one.
Included from orchestrator-configmap.yaml, which every render contains, so they always run.
*/}}
{{- define "agentic.validate" -}}
{{- /* The surfaces a deployment may turn off (card ANR-655). A value that removes a component removes what exists for it only,
       and refuses the settings that would then point at nothing: the render is a deployment, not a half of one. */ -}}
{{- if not (kindIs "bool" .Values.web.enabled) -}}
{{- fail (printf "web.enabled must be true or false, got %v" .Values.web.enabled) -}}
{{- end -}}
{{- if not (kindIs "bool" .Values.edge.enabled) -}}
{{- fail (printf "edge.enabled must be true or false, got %v" .Values.edge.enabled) -}}
{{- end -}}
{{- if not .Values.edge.enabled -}}
{{- if .Values.ingress.enabled -}}
{{- fail "edge.enabled: false needs ingress.enabled: false: the Ingress sends the host to the edge, which is not rendered, so the host would answer nothing" -}}
{{- end -}}
{{- if and .Values.auth.browser.enabled (not .Values.web.apiOrigin) -}}
{{- fail "edge.enabled: false needs auth.browser.enabled: false, or web.apiOrigin: the browser's tokens are obtained at the edge's routes (ADR 0054), which are not rendered without it, unless web.apiOrigin names the external edge the page calls instead" -}}
{{- end -}}
{{- if include "agentic.oauth2Redis" . -}}
{{- fail "edge.enabled: false needs oauth2Proxy.sessionStore: cookie: the Redis holds oauth2-proxy's sessions, and oauth2-proxy is not rendered without the edge" -}}
{{- end -}}
{{- end -}}
{{- if and .Values.edge.enabled (not .Values.web.enabled) -}}
{{- fail "web.enabled: false needs edge.enabled: false: the edge's catch-all routes the browser to this chart's web Service, which is not rendered without it" -}}
{{- end -}}
{{- /* The web behind an external edge (`web.apiOrigin`): this chart's edge off, the page on its own host, the API on another origin whose
       edge (not this chart's) routes the API and answers CORS. The page signs in itself and sends DPoP-bound tokens (ADR 0054), because a
       cookie of this host never reaches that origin. The value goes into the web's /config.json and its content security policy. */ -}}
{{- $apiOrigin := default "" .Values.web.apiOrigin -}}
{{- if not (kindIs "string" $apiOrigin) -}}
{{- fail (printf "web.apiOrigin must be a string such as https://api.example.com, got %v" $apiOrigin) -}}
{{- end -}}
{{- if $apiOrigin -}}
{{- if not (regexMatch "^https://[a-z0-9]([a-z0-9.-]*[a-z0-9])?(:[0-9]{1,5})?$" $apiOrigin) -}}
{{- fail (printf "web.apiOrigin must be an https origin in its normal form, such as https://api.example.com: a lower-case host, no path, query, fragment, credentials, quote, space or trailing slash (it goes into the web's content security policy), got %q" $apiOrigin) -}}
{{- end -}}
{{- if hasSuffix ":443" $apiOrigin -}}
{{- fail (printf "web.apiOrigin %q names https's default port, which a browser leaves out of an origin: write it without the port" $apiOrigin) -}}
{{- end -}}
{{- if not .Values.web.enabled -}}
{{- fail "web.apiOrigin needs web.enabled: true: it is the API origin of this chart's web, which is not rendered" -}}
{{- end -}}
{{- if .Values.edge.enabled -}}
{{- fail "web.apiOrigin needs edge.enabled: false: with this chart's edge the API is on the page's own origin. The web behind an external edge turns this chart's edge off" -}}
{{- end -}}
{{- if not .Values.auth.browser.enabled -}}
{{- fail "web.apiOrigin needs auth.browser.enabled: true: a page on another origin than the API has no cookie there, so it signs in itself and sends DPoP-bound tokens (ADR 0054)" -}}
{{- end -}}
{{- if not (has (toString .Values.auth.mode) (list "jwt_or_edge" "edge")) -}}
{{- fail (printf "web.apiOrigin needs auth.mode jwt_or_edge or edge, got %v: the external edge verifies the page's DPoP proofs and stamps the request, and the orchestrator verifies no proof in this shape (ADR 0119)" .Values.auth.mode) -}}
{{- end -}}
{{- end -}}
{{- $webCallers := default list .Values.networkPolicy.webCallers -}}
{{- if not (kindIs "slice" $webCallers) -}}
{{- fail (printf "networkPolicy.webCallers must be a list of { namespace, matchLabels }, got %s" (kindOf $webCallers)) -}}
{{- end -}}
{{- range $i, $c := $webCallers -}}
{{- if not (kindIs "map" $c) -}}
{{- fail (printf "networkPolicy.webCallers[%d] must be a map with namespace and matchLabels, got %s" $i (kindOf $c)) -}}
{{- end -}}
{{- $cNS := toString (default "" $c.namespace) -}}
{{- $cLabels := default dict $c.matchLabels -}}
{{- if not (regexMatch "^[a-z0-9]([-a-z0-9]*[a-z0-9])?$" $cNS) -}}
{{- fail (printf "networkPolicy.webCallers[%d].namespace must be a Kubernetes namespace name (lower-case letters, digits and -, a letter or a digit at both ends), got %q: a peer with no namespace admits nothing" $i $cNS) -}}
{{- end -}}
{{- if or (not (kindIs "map" $cLabels)) (not $cLabels) -}}
{{- fail (printf "networkPolicy.webCallers[%d].matchLabels must be a map of labels selecting the caller's pods: a peer with no pod selector admits every pod of the namespace" $i) -}}
{{- end -}}
{{- end -}}
{{- if and $webCallers (not $apiOrigin) -}}
{{- fail "networkPolicy.webCallers needs web.apiOrigin: with this chart's edge on, the web admits that edge alone, and with no web on another host there is no other caller to name" -}}
{{- end -}}
{{- if and $apiOrigin .Values.networkPolicy.enabled (not $webCallers) -}}
{{- fail "web.apiOrigin with networkPolicy.enabled needs networkPolicy.webCallers (a namespace and matchLabels each): with this chart's edge off, the web's policy would admit no pod, and the deployment's ingress or gateway is what serves its host" -}}
{{- end -}}
{{- /* The Platform API under /v1 (ADR 0045). The browser calls it on the app's own host, so there is no CORS and the policy header is
       not widened: with this chart's edge the address is this host and the edge sends /v1 to `edge.platformApiUpstream`; behind an external
       edge it is `web.apiOrigin`, and that edge routes /v1. The upstream is plain http and carries tokens, so it is a Service of this
       cluster; it is also written into the Caddyfile, so nothing but a name and a port passes. */ -}}
{{- $platformUrl := default "" .Values.web.platformApiUrl -}}
{{- if not (kindIs "string" $platformUrl) -}}
{{- fail (printf "web.platformApiUrl must be a string such as https://chat.example.com, got %v" $platformUrl) -}}
{{- end -}}
{{- $upstream := default "" .Values.edge.platformApiUpstream -}}
{{- if not (kindIs "string" $upstream) -}}
{{- fail (printf "edge.platformApiUpstream must be a string such as platform-api.namespace.svc:8080, got %v" $upstream) -}}
{{- end -}}
{{- if $upstream -}}
{{- $label := "[a-z0-9]([-a-z0-9]*[a-z0-9])?" -}}
{{- if or (not (regexMatch (printf "^%s(\\.%s\\.svc(\\.cluster\\.local)?)?:[0-9]{1,5}$" $label $label) $upstream)) (gt (atoi (regexFind "[0-9]+$" $upstream)) 65535) -}}
{{- fail (printf "edge.platformApiUpstream must be a Service of this cluster and its port, such as platform-api.namespace.svc:8080 (no scheme or path: the edge calls it over plain http, with the person's token), got %q" $upstream) -}}
{{- end -}}
{{- if not .Values.edge.enabled -}}
{{- fail "edge.platformApiUpstream needs edge.enabled: true: it is where this chart's edge sends /v1. An external edge routes /v1 itself" -}}
{{- end -}}
{{- if not $platformUrl -}}
{{- fail "edge.platformApiUpstream needs web.platformApiUrl: without it the web shows no admin area, and the route would be open for nobody" -}}
{{- end -}}
{{- end -}}
{{- if $platformUrl -}}
{{- if not .Values.web.enabled -}}
{{- fail "web.platformApiUrl needs web.enabled: true: it goes into the /config.json of this chart's web, which is not rendered" -}}
{{- end -}}
{{- if .Values.edge.enabled -}}
{{- if ne $platformUrl (printf "https://%s" .Values.host) -}}
{{- fail (printf "web.platformApiUrl must be https://%s, the app's own host, where this chart's edge serves /v1, got %q" .Values.host $platformUrl) -}}
{{- end -}}
{{- if not $upstream -}}
{{- fail "web.platformApiUrl needs edge.platformApiUpstream (the Platform API's Service and port): this chart's edge has nowhere to send /v1" -}}
{{- end -}}
{{- else -}}
{{- if not $apiOrigin -}}
{{- fail "web.platformApiUrl with edge.enabled: false needs web.apiOrigin: only an external edge can then route /v1" -}}
{{- end -}}
{{- if ne $platformUrl $apiOrigin -}}
{{- fail (printf "web.platformApiUrl must be web.apiOrigin (%q), where the external edge serves the API, got %q" $apiOrigin $platformUrl) -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- /* `server.publicOrigin`, `server.minClientVersion` and `auth.signingClients` (ADR 0087, docs/api/client-version.md). The orchestrator
       checks the same rules when it reads its file; the render says so first, with the chart's key. */ -}}
{{- $origin := default "" .Values.server.publicOrigin -}}
{{- if not (kindIs "string" $origin) -}}
{{- fail (printf "server.publicOrigin must be a string such as https://api.example.com, got %v" $origin) -}}
{{- end -}}
{{- if and $origin (not (regexMatch "^https://[a-z0-9]([a-z0-9.-]*[a-z0-9])?(:[0-9]{1,5})?$" $origin)) -}}
{{- fail (printf "server.publicOrigin must be an https origin in its normal form, such as https://api.example.com: a lower-case host, no path, query, fragment, credentials or trailing slash, got %q" $origin) -}}
{{- end -}}
{{- $minClient := default "" .Values.server.minClientVersion -}}
{{- if not (kindIs "string" $minClient) -}}
{{- fail (printf "server.minClientVersion must be a string such as \"4.0.0\" (a number loses its zeros), got %v" $minClient) -}}
{{- end -}}
{{- if and $minClient (not (regexMatch "^[0-9]{1,9}(\\.[0-9]{1,9}){0,3}$" $minClient)) -}}
{{- fail (printf "server.minClientVersion must be one to four dotted numbers of at most nine digits, such as 4.0.0, got %q" $minClient) -}}
{{- end -}}
{{- $signing := default list .Values.auth.signingClients -}}
{{- if not (kindIs "slice" $signing) -}}
{{- fail (printf "auth.signingClients must be a list of client ids, got %s" (kindOf $signing)) -}}
{{- end -}}
{{- if gt (len $signing) 64 -}}
{{- fail "auth.signingClients holds at most 64 clients" -}}
{{- end -}}
{{- range $i, $c := $signing -}}
{{- if not (and (kindIs "string" $c) (regexMatch "^[!-~]{1,256}$" $c)) -}}
{{- fail (printf "auth.signingClients[%d] must be a client id: 1 to 256 printable characters, no space" $i) -}}
{{- end -}}
{{- if has $c (slice $signing 0 $i) -}}
{{- fail (printf "auth.signingClients[%d] lists a client more than once" $i) -}}
{{- end -}}
{{- end -}}
{{- if and $signing (not $origin) -}}
{{- fail "auth.signingClients needs server.publicOrigin: it is the audience a signed prompt is made for, and the orchestrator refuses to start without it" -}}
{{- end -}}
{{- /* `orchestrator.basePath` (`server.basePath`, the owner's decision of 2026-12-03): every route of the orchestrator but its probes moves
       under it, and nothing stays at the old paths. This chart's edge and web call `/api`, `/agui` and the OAuth callback at the root, so a
       base path other than `/` is for the shape whose only caller is a gateway or a BFF of the deployment's (edge and web off). The
       orchestrator checks the rest of the rule (no `.` or `..` segment) when it reads its file. */ -}}
{{- $basePath := .Values.orchestrator.basePath | default "/" -}}
{{- if not (kindIs "string" $basePath) -}}
{{- fail (printf "orchestrator.basePath must be a string such as /chat, got %v" $basePath) -}}
{{- end -}}
{{- if not (regexMatch "^(/|(/[A-Za-z0-9._~-]+)+)$" $basePath) -}}
{{- fail (printf "orchestrator.basePath must be / or a path such as /chat: a / and segments of letters, digits, -, ., _ or ~, with no trailing slash, got %q" $basePath) -}}
{{- end -}}
{{- if and (ne $basePath "/") .Values.edge.enabled -}}
{{- fail "orchestrator.basePath other than / needs edge.enabled: false: this chart's edge and web call the orchestrator at /api and /agui, which a base path no longer serves" -}}
{{- end -}}
{{- if and (not .Values.web.enabled) .Values.mobileAppLinks.enabled -}}
{{- fail "web.enabled: false needs mobileAppLinks.enabled: false: the association documents are a ConfigMap of the web and are served by the edge, neither of which is rendered" -}}
{{- end -}}
{{- /* The BFF peer of the orchestrator's policy: a namespace and the labels of its pods, or nothing at all. A namespace without
       labels (or labels without one) is refused: an empty selector admits every pod of the namespace. With the edge off and the
       policies on it is required, because the BFF is then the only caller the deployment names. */ -}}
{{- $bff := default dict .Values.networkPolicy.bff -}}
{{- if not (kindIs "map" $bff) -}}
{{- fail (printf "networkPolicy.bff must be a map with namespace and matchLabels, got %s" (kindOf $bff)) -}}
{{- end -}}
{{- $bffNS := toString (default "" $bff.namespace) -}}
{{- $bffLabels := default dict $bff.matchLabels -}}
{{- if not (kindIs "map" $bffLabels) -}}
{{- fail (printf "networkPolicy.bff.matchLabels must be a map of labels selecting the BFF's pods, got %s" (kindOf $bffLabels)) -}}
{{- end -}}
{{- if and $bffNS (not $bffLabels) -}}
{{- fail "networkPolicy.bff.namespace needs networkPolicy.bff.matchLabels: a peer with no pod selector admits every pod of the namespace" -}}
{{- end -}}
{{- if and $bffLabels (not $bffNS) -}}
{{- fail "networkPolicy.bff.matchLabels needs networkPolicy.bff.namespace: name the namespace the BFF's pods run in" -}}
{{- end -}}
{{- if and $bffNS (not (regexMatch "^[a-z0-9]([-a-z0-9]*[a-z0-9])?$" $bffNS)) -}}
{{- fail (printf "networkPolicy.bff.namespace must be a Kubernetes namespace name (lower-case letters, digits and -, a letter or a digit at both ends), got %q" $bffNS) -}}
{{- end -}}
{{- /* The other callers of the orchestrator (`networkPolicy.callers`): the same rules as `bff`, for each entry. */ -}}
{{- $callers := default list .Values.networkPolicy.callers -}}
{{- if not (kindIs "slice" $callers) -}}
{{- fail (printf "networkPolicy.callers must be a list of { namespace, matchLabels }, got %s" (kindOf $callers)) -}}
{{- end -}}
{{- range $i, $c := $callers -}}
{{- if not (kindIs "map" $c) -}}
{{- fail (printf "networkPolicy.callers[%d] must be a map with namespace and matchLabels, got %s" $i (kindOf $c)) -}}
{{- end -}}
{{- $cNS := toString (default "" $c.namespace) -}}
{{- $cLabels := default dict $c.matchLabels -}}
{{- if not (regexMatch "^[a-z0-9]([-a-z0-9]*[a-z0-9])?$" $cNS) -}}
{{- fail (printf "networkPolicy.callers[%d].namespace must be a Kubernetes namespace name (lower-case letters, digits and -, a letter or a digit at both ends), got %q: a peer with no namespace admits nothing" $i $cNS) -}}
{{- end -}}
{{- if or (not (kindIs "map" $cLabels)) (not $cLabels) -}}
{{- fail (printf "networkPolicy.callers[%d].matchLabels must be a map of labels selecting the caller's pods: a peer with no pod selector admits every pod of the namespace" $i) -}}
{{- end -}}
{{- end -}}
{{- if and .Values.networkPolicy.enabled (not .Values.edge.enabled) (not (include "agentic.callers" .)) -}}
{{- fail "edge.enabled: false with networkPolicy.enabled needs networkPolicy.bff or networkPolicy.callers (a namespace and matchLabels each): the orchestrator would then admit no caller at all, and the BFF or the edge in front of it is what calls it" -}}
{{- end -}}
{{- /* The example alert rules (ANR-339): closed booleans, thresholds that can fire and are not always firing, and a `for` that is above zero (a rule on one
       sample is not "for a while"). The numbers are checked whether or not the rules are on, as the rate limit's are. */ -}}
{{- include "agentic.validateAlerts" . -}}
{{- /* The model-credential injector (ADR 0084, S9): every value it needs, so a half-configured injector stops the
render instead of producing a route that forwards the client's own Authorization. */ -}}
{{- if not (kindIs "bool" .Values.injector.enabled) -}}
{{- fail (printf "injector.enabled must be true or false, got %v" .Values.injector.enabled) -}}
{{- end -}}
{{- if .Values.injector.enabled -}}
{{- /* ADR 0108: the lease's account is the person's `sub`; with any other claim every lease is 422 account_not_opaque. */ -}}
{{- if ne (toString .Values.auth.userClaim) "sub" -}}
{{- fail (printf "injector.enabled needs auth.userClaim: sub, got %q: the lease names the person's sub as the account, and an e-mail address is refused (422 account_not_opaque) on every call (ADR 0108)" (toString .Values.auth.userClaim)) -}}
{{- end -}}
{{- if not (and (kindIs "string" .Values.injector.gatewayClassName) .Values.injector.gatewayClassName) -}}
{{- fail "injector.gatewayClassName is required when the injector is on: the GatewayClass of the Envoy Gateway installation" -}}
{{- end -}}
{{- if not (and (kindIs "string" .Values.injector.upstream.url) .Values.injector.upstream.url) -}}
{{- fail "injector.upstream.url is required when the injector is on: the OpenAI-compatible endpoint it fronts" -}}
{{- end -}}
{{- $upstream := urlParse .Values.injector.upstream.url -}}
{{- if not (and (has $upstream.scheme (list "http" "https")) $upstream.hostname) -}}
{{- fail (printf "injector.upstream.url must be an http or https URL with a host, got %q" .Values.injector.upstream.url) -}}
{{- end -}}
{{- $port := regexFind ":[0-9]+$" $upstream.host | trimPrefix ":" -}}
{{- if and $port (or (lt (int $port) 1) (gt (int $port) 65535)) -}}
{{- fail (printf "injector.upstream.url has a port outside 1-65535: %q" $port) -}}
{{- end -}}
{{- if not (and (kindIs "string" .Values.injector.model) .Values.injector.model) -}}
{{- fail "injector.model is required when the injector is on: the model name the route selects" -}}
{{- end -}}
{{- if not (and (kindIs "string" .Values.injector.modelHeader) .Values.injector.modelHeader) -}}
{{- fail "injector.modelHeader is required when the injector is on" -}}
{{- end -}}
{{- if not (regexMatch "^[A-Za-z0-9!#$%&'*+.^_`|~-]+$" .Values.injector.modelHeader) -}}
{{- fail (printf "injector.modelHeader is not an HTTP header name: %q" .Values.injector.modelHeader) -}}
{{- end -}}
{{- if and (not .Values.injector.broker.url) (not .Values.orchestrator.internal.enabled) -}}
{{- fail "injector needs the broker's run-lease route: set injector.broker.url, or turn on orchestrator.internal (the default address is its listener)" -}}
{{- end -}}
{{- $broker := include "agentic.injector.brokerUrl" . -}}
{{- $brokerURL := urlParse $broker -}}
{{- if not (and (has $brokerURL.scheme (list "http" "https")) $brokerURL.host) -}}
{{- fail (printf "the injector's broker URL must be an http or https URL with a host, got %q" $broker) -}}
{{- end -}}
{{- if and .Values.externalSecrets.enabled (not (and (kindIs "string" .Values.injector.broker.tokenProperty) .Values.injector.broker.tokenProperty)) -}}
{{- fail "injector.broker.tokenProperty is required with externalSecrets.enabled: the AWS property of the injector's own token" -}}
{{- end -}}
{{- if not (and (kindIs "float64" .Values.injector.broker.cacheTtlSecs) (ge (int .Values.injector.broker.cacheTtlSecs) 1) (le (int .Values.injector.broker.cacheTtlSecs) 30)) -}}
{{- fail (printf "injector.broker.cacheTtlSecs must be a number between 1 and 30 (the lease is at most 30 s), got %v" .Values.injector.broker.cacheTtlSecs) -}}
{{- end -}}
{{- /* The person's balance (ADR 0084 decision 7) is optional since the bridge of ADR 0101 (amended 2026-11-30): with no URL
nothing reads it and the model gateway's own limiter is the one check. Set, every part of it is validated. */ -}}
{{- $budget := .Values.injector.budget -}}
{{- if not (kindIs "string" $budget.url) -}}
{{- fail (printf "injector.budget.url must be a string, got %v" $budget.url) -}}
{{- end -}}
{{- if $budget.url -}}
{{- if not (regexMatch "^https?://[^/@?#\\s]+/?$" $budget.url) -}}
{{- fail (printf "injector.budget.url must be an http or https URL with a host, no credential, path, query or fragment (the route is appended), got %q" $budget.url) -}}
{{- end -}}
{{- if and .Values.externalSecrets.enabled (not (and (kindIs "string" $budget.tokenProperty) $budget.tokenProperty)) -}}
{{- fail "injector.budget.tokenProperty is required with externalSecrets.enabled: the AWS property of the ledger's shared secret" -}}
{{- end -}}
{{- if not (and (kindIs "float64" $budget.cacheTtlSecs) (ge (int $budget.cacheTtlSecs) 1) (le (int $budget.cacheTtlSecs) 30)) -}}
{{- fail (printf "injector.budget.cacheTtlSecs must be a number between 1 and 30 (a stale balance lets a person overspend), got %v" $budget.cacheTtlSecs) -}}
{{- end -}}
{{- end -}}
{{- /* The header the account id travels in, upstream only. */ -}}
{{- $acct := .Values.injector.accountHeader -}}
{{- if not (and (kindIs "string" $acct) (regexMatch "^[a-z0-9][a-z0-9-]*$" $acct)) -}}
{{- fail (printf "injector.accountHeader must be a lower-case HTTP header name (letters, digits and -), got %v" $acct) -}}
{{- end -}}
{{- if has $acct (list "authorization" "host" "content-type" "content-length" "x-run-id" "x-budget-remaining" "x-forwarded-for") -}}
{{- fail (printf "injector.accountHeader must not be %q: the injector or the proxy owns that header" $acct) -}}
{{- end -}}
{{- /* Who may call the injector. */ -}}
{{- $mode := toString .Values.injector.agentIdentity.mode -}}
{{- if not (has $mode (list "tokenReview" "anonymous")) -}}
{{- fail (printf "injector.agentIdentity.mode must be tokenReview or anonymous, got %q" $mode) -}}
{{- end -}}
{{- if eq $mode "anonymous" -}}
{{- $anon := .Values.injector.agentIdentity.anonymous -}}
{{- if not (and (kindIs "string" $anon.namespace) (regexMatch "^[a-z0-9]([a-z0-9-]*[a-z0-9])?$" $anon.namespace)) -}}
{{- fail "injector.agentIdentity.anonymous.namespace is required with the anonymous mode and is a namespace name: the NetworkPolicy admits the agents' namespace only, and an empty selector would admit every pod" -}}
{{- end -}}
{{- if not (kindIs "map" $anon.matchLabels) -}}
{{- fail "injector.agentIdentity.anonymous.matchLabels must be a map of pod labels" -}}
{{- end -}}
{{- if not (regexMatch "^[a-z0-9]([a-z0-9-]*[a-z0-9])?$" (toString .Values.injector.envoyNamespace)) -}}
{{- fail "injector.envoyNamespace must be a namespace name: the namespace of the injector Gateway's proxy pods" -}}
{{- end -}}
{{- end -}}
{{- if not (and (kindIs "float64" .Values.injector.authorino.replicas) (ge (int .Values.injector.authorino.replicas) 1)) -}}
{{- fail (printf "injector.authorino.replicas must be a positive number, got %v" .Values.injector.authorino.replicas) -}}
{{- end -}}
{{- if not (kindIs "slice" .Values.injector.authorino.audiences) -}}
{{- fail "injector.authorino.audiences must be a list of audiences for the agent's service-account token" -}}
{{- end -}}
{{- range .Values.injector.authorino.audiences -}}
{{- if not (kindIs "string" .) -}}
{{- fail (printf "injector.authorino.audiences must be strings, got %v" .) -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- /* The platform's agent registry (ANR-685): a URL the binary accepts and a token that is a reference, the two together. */ -}}
{{- $reg := .Values.orchestrator.agents.registry -}}
{{- if not (and (kindIs "string" $reg.url) (kindIs "string" $reg.tokenProperty)) -}}
{{- fail "orchestrator.agents.registry.url and orchestrator.agents.registry.tokenProperty must be strings (the token is the AWS property's name, never a value)" -}}
{{- end -}}
{{- if and $reg.url (not $reg.tokenProperty) -}}
{{- fail "orchestrator.agents.registry.url needs orchestrator.agents.registry.tokenProperty: the AWS property of the registry's bearer" -}}
{{- end -}}
{{- if and $reg.tokenProperty (not $reg.url) -}}
{{- fail "orchestrator.agents.registry.tokenProperty needs orchestrator.agents.registry.url: a token for a registry nobody reads" -}}
{{- end -}}
{{- if $reg.url -}}
{{- if not (regexMatch "^https?://[^/@?#\\s]+(/[^?#\\s]*)?$" $reg.url) -}}
{{- fail (printf "orchestrator.agents.registry.url must be an http or https URL with a host, no credential, query or fragment, got %q" $reg.url) -}}
{{- end -}}
{{- end -}}
{{- /* A person's own cloud agents (ADR 0131): a map, only with the provisioner (a cloud agent is made through it), and no form sets an
       audience (a person's agent is for administrators alone on the platform; its owner reaches it through the orchestrator). */ -}}
{{- $ca := .Values.orchestrator.cloudAgents -}}
{{- if not (kindIs "invalid" $ca) -}}
{{- if not (kindIs "map" $ca) -}}
{{- fail "orchestrator.cloudAgents must be a map (empty: off)" -}}
{{- end -}}
{{- if $ca -}}
{{- if not (and (kindIs "map" .Values.orchestrator.provisioner) .Values.orchestrator.provisioner.url) -}}
{{- fail "orchestrator.cloudAgents needs orchestrator.provisioner.url: a cloud agent is made on the platform through the provisioner" -}}
{{- end -}}
{{- if kindIs "map" $ca.forms -}}
{{- range $kind, $form := $ca.forms -}}
{{- if and (kindIs "map" $form) (hasKey $form "audience") -}}
{{- fail (printf "orchestrator.cloudAgents.forms.%s sets audience: leave it out, a person's agent must not be listed to everyone" (toString $kind)) -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- /* A person's own model keys (ADR 0137): a map; the vault is https only and there is no insecure option. A key travels in the body of the write to the vault, and this
       chart deploys no development stack, so `allowInsecure` is refused here as the orchestrator refuses it when server.environment is production. */ -}}
{{- $ok := .Values.orchestrator.ownKeys -}}
{{- if not (kindIs "invalid" $ok) -}}
{{- if not (kindIs "map" $ok) -}}
{{- fail "orchestrator.ownKeys must be a map (empty: off)" -}}
{{- end -}}
{{- if $ok -}}
{{- if hasKey $ok "allowInsecure" -}}
{{- fail "orchestrator.ownKeys.allowInsecure is not allowed: a key travels in the body of the write to the vault, and this chart serves real people" -}}
{{- end -}}
{{- if not (and (kindIs "slice" $ok.providers) $ok.providers) -}}
{{- fail "orchestrator.ownKeys.providers must be a list of at least one provider" -}}
{{- end -}}
{{- if not (and (kindIs "map" $ok.vault) (kindIs "string" $ok.vault.address) (hasPrefix "https://" $ok.vault.address)) -}}
{{- fail "orchestrator.ownKeys.vault.address must be an https:// URL" -}}
{{- end -}}
{{- if not (and (kindIs "map" $ok.gateway) (kindIs "string" $ok.gateway.url) (regexMatch "^https?://[^/@?#\\s]+(/[^?#\\s]*)?$" $ok.gateway.url)) -}}
{{- fail "orchestrator.ownKeys.gateway.url must be an http:// or https:// URL with a host" -}}
{{- end -}}
{{- if not (and (kindIs "map" $ok.gateway) (kindIs "string" $ok.gateway.audience) $ok.gateway.audience) -}}
{{- fail "orchestrator.ownKeys.gateway.audience is required: it must equal the gateway's identity.signedAgents.audience" -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- /* A person's own agents on the platform (ADR 0022, ANR-806, ANR-1655): the two halves go together, the kinds are the closed set the
       orchestrator compiles, every kind has exactly one form, and the credential is the deployment's workload certificate. */ -}}
{{- $prov := .Values.orchestrator.provisioner -}}
{{- if not (kindIs "map" $prov) -}}
{{- fail "orchestrator.provisioner must be a map" -}}
{{- end -}}
{{- if not (kindIs "string" $prov.url) -}}
{{- fail "orchestrator.provisioner.url must be a string (empty: off)" -}}
{{- end -}}
{{- if not (kindIs "slice" $prov.kinds) -}}
{{- fail "orchestrator.provisioner.kinds must be a list of coder" -}}
{{- end -}}
{{- if not (kindIs "map" $prov.forms) -}}
{{- fail "orchestrator.provisioner.forms must map each kind to its agent form" -}}
{{- end -}}
{{- if not (kindIs "map" $prov.credentials) -}}
{{- fail "orchestrator.provisioner.credentials must be a map" -}}
{{- end -}}
{{- if $prov.url -}}
{{- if not (regexMatch "^https://[^/@?#\\s]+(/[^?#\\s]*)?$" $prov.url) -}}
{{- fail (printf "orchestrator.provisioner.url must be an https URL with a host, no credential, query or fragment: the workload certificate is presented on a TLS connection, got %q" $prov.url) -}}
{{- end -}}
{{- if ne (toString .Values.auth.userClaim) "sub" -}}
{{- fail "orchestrator.provisioner needs auth.userClaim: sub: an agent's account is the person's sub, and a deployment keyed by e-mail has none" -}}
{{- end -}}
{{- if not $prov.kinds -}}
{{- fail "orchestrator.provisioner.kinds is empty: name coder" -}}
{{- end -}}
{{- $known := list "coder" -}}
{{- $seen := list -}}
{{- range $prov.kinds -}}
{{- $kind := toString . -}}
{{- if not (has $kind $known) -}}
{{- fail (printf "orchestrator.provisioner.kinds has %q, which is not coder" $kind) -}}
{{- end -}}
{{- if has $kind $seen -}}
{{- fail (printf "orchestrator.provisioner.kinds names %q twice: one agent of a kind per person" $kind) -}}
{{- end -}}
{{- $seen = append $seen $kind -}}
{{- end -}}
{{- range $kind := $prov.kinds -}}
{{- if not (hasKey $prov.forms (toString $kind)) -}}
{{- fail (printf "orchestrator.provisioner.forms has no form for %q: every kind in kinds needs one" (toString $kind)) -}}
{{- end -}}
{{- end -}}
{{- range $kind, $_ := $prov.forms -}}
{{- if not (has (toString $kind) $seen) -}}
{{- fail (printf "orchestrator.provisioner.forms has a form for %q, which is not in kinds" (toString $kind)) -}}
{{- end -}}
{{- end -}}
{{- /* A message to an agent whose id or alias is the kind's prefix is the only thing that makes that person's agent. */ -}}
{{- range $kind := $prov.kinds -}}
{{- $named := false -}}
{{- range $.Values.agents -}}
{{- if or (eq (toString .id) (toString $kind)) (has (toString $kind) (.aliases | default list)) -}}
{{- $named = true -}}
{{- end -}}
{{- end -}}
{{- if not $named -}}
{{- fail (printf "orchestrator.provisioner.kinds names %q, but no agent in agents has the id or alias %q: a message to that name is what makes one" (toString $kind) (toString $kind)) -}}
{{- end -}}
{{- end -}}
{{- $cred := $prov.credentials -}}
{{- if ne (toString $cred.type) "openbao-pki" -}}
{{- fail (printf "orchestrator.provisioner.credentials.type must be openbao-pki in a deployment, got %q (dev-oidc is the development adapter)" (toString $cred.type)) -}}
{{- end -}}
{{- if not (regexMatch "^https://[^/@?#\\s]+(/[^?#\\s]*)?$" (toString $cred.address)) -}}
{{- fail (printf "orchestrator.provisioner.credentials.address must be an https URL (the workload certificate is presented on a TLS connection), got %q" (toString $cred.address)) -}}
{{- end -}}
{{- range $key := list "authRole" "pkiRole" "spiffeId" -}}
{{- if not (index $cred $key) -}}
{{- fail (printf "orchestrator.provisioner.credentials.%s is required: the workload certificate has no default" $key) -}}
{{- end -}}
{{- end -}}
{{- /* The pod's identity for OpenBao's Kubernetes auth (ANR-810): the chart owns the token file, so a value of the deployer's would name a
       file that is not mounted. */ -}}
{{- if hasKey $cred "serviceAccountTokenFile" -}}
{{- fail "orchestrator.provisioner.credentials.serviceAccountTokenFile is set by the chart (the projected token it mounts): remove it, and set orchestrator.provisioner.token.audience for the audience" -}}
{{- end -}}
{{- $tok := $prov.token -}}
{{- if not (kindIs "map" $tok) -}}
{{- fail "orchestrator.provisioner.token must be a map" -}}
{{- end -}}
{{- if not (and (kindIs "string" $tok.audience) (regexMatch "^[^\\s]{1,253}$" $tok.audience)) -}}
{{- fail (printf "orchestrator.provisioner.token.audience must be one word of 1 to 253 characters (the audience of OpenBao's Kubernetes auth role), got %q" (toString $tok.audience)) -}}
{{- end -}}
{{- $exp := int64 $tok.expirationSeconds -}}
{{- if or (lt $exp 600) (gt $exp 86400) -}}
{{- fail (printf "orchestrator.provisioner.token.expirationSeconds must be 600 to 86400 (a projected token's bounds), got %v" $tok.expirationSeconds) -}}
{{- end -}}
{{- /* CA bundles: each file the configuration names must be mounted, and each mount must be a file the configuration names. */ -}}
{{- if not (kindIs "slice" $prov.caBundles) -}}
{{- fail "orchestrator.provisioner.caBundles must be a list of { configMap or secret, key, path }" -}}
{{- end -}}
{{- $paths := list -}}
{{- range $i, $b := $prov.caBundles -}}
{{- if not (kindIs "map" $b) -}}
{{- fail (printf "orchestrator.provisioner.caBundles[%d] must be a map of configMap or secret, key and path" $i) -}}
{{- end -}}
{{- if not (ne (empty $b.configMap) (empty $b.secret)) -}}
{{- fail (printf "orchestrator.provisioner.caBundles[%d] needs exactly one of configMap and secret (the name of the object to mount)" $i) -}}
{{- end -}}
{{- range $src := list "configMap" "secret" -}}
{{- $n := index $b $src -}}
{{- if and $n (not (and (kindIs "string" $n) (regexMatch "^[a-z0-9]([-a-z0-9.]{0,251}[a-z0-9])?$" $n))) -}}
{{- fail (printf "orchestrator.provisioner.caBundles[%d].%s must be a DNS-1123 name, got %q" $i $src (toString $n)) -}}
{{- end -}}
{{- end -}}
{{- if not (and (kindIs "string" $b.key) (regexMatch "^[-._a-zA-Z0-9]{1,253}$" $b.key) (ne $b.key ".") (ne $b.key "..")) -}}
{{- fail (printf "orchestrator.provisioner.caBundles[%d].key must be a key of the object (letters, digits, '-', '_' and '.'), got %q" $i (toString $b.key)) -}}
{{- end -}}
{{- if not (and (kindIs "string" $b.path) (regexMatch "^/([-._a-zA-Z0-9]+/)*[-_a-zA-Z0-9][-._a-zA-Z0-9]*$" $b.path)) -}}
{{- fail (printf "orchestrator.provisioner.caBundles[%d].path must be an absolute path to a file (no '..', no trailing '/'), got %q" $i (toString $b.path)) -}}
{{- end -}}
{{- if or (has "." (splitList "/" $b.path)) (has ".." (splitList "/" $b.path)) -}}
{{- fail (printf "orchestrator.provisioner.caBundles[%d].path must not contain a '.' or '..' part, got %q" $i $b.path) -}}
{{- end -}}
{{- range $taken := list "/etc/orchestrator" "/run/secrets/orchestrator" "/run/secrets/db" "/run/secrets/openbao-ca" "/run/secrets/dac-plane-bearer" "/run/secrets/dac-plane-ca" "/run/secrets/model-injector" "/var/run/secrets" "/var/lib/orchestrator" "/tmp" -}}
{{- if or (eq $b.path $taken) (hasPrefix (printf "%s/" $taken) $b.path) -}}
{{- fail (printf "orchestrator.provisioner.caBundles[%d].path %q is inside %s, which the orchestrator pod mounts for something else: pick another directory (e.g. /etc/orchestrator-ca/)" $i $b.path $taken) -}}
{{- end -}}
{{- end -}}
{{- if has $b.path $paths -}}
{{- fail (printf "orchestrator.provisioner.caBundles names the path %q twice" $b.path) -}}
{{- end -}}
{{- $paths = append $paths $b.path -}}
{{- end -}}
{{- $named := list -}}
{{- /* a file the model keys' vault or gateway names is read by the same orchestrator, from the same list of mounts */ -}}
{{- $ownCas := list -}}
{{- if kindIs "map" .Values.orchestrator.ownKeys -}}
{{- range $where := list "vault" "gateway" -}}
{{- $section := index $.Values.orchestrator.ownKeys $where -}}
{{- if and (kindIs "map" $section) $section.caFile -}}
{{- $ownCas = append $ownCas $section.caFile -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- $projectsCa := "" -}}
{{- if kindIs "map" .Values.orchestrator.projects.gateway -}}
{{- $projectsCa = .Values.orchestrator.projects.gateway.caFile | default "" -}}
{{- end -}}
{{- if $projectsCa -}}
{{- if not (has $projectsCa $paths) -}}
{{- fail (printf "orchestrator.projects.gateway.caFile is %q, but no orchestrator.provisioner.caBundles entry mounts a file there" $projectsCa) -}}
{{- end -}}
{{- $named = append $named $projectsCa -}}
{{- end -}}
{{- range $f := $ownCas -}}
{{- if not (has $f $paths) -}}
{{- fail (printf "orchestrator.ownKeys names the CA file %q, but no orchestrator.provisioner.caBundles entry mounts a file there" $f) -}}
{{- end -}}
{{- $named = append $named $f -}}
{{- end -}}
{{- range $key := list "caFile" "serverCaFile" -}}
{{- $f := index $cred $key -}}
{{- if $f -}}
{{- if not (kindIs "string" $f) -}}
{{- fail (printf "orchestrator.provisioner.credentials.%s must be a path" $key) -}}
{{- end -}}
{{- if not (has $f $paths) -}}
{{- fail (printf "orchestrator.provisioner.credentials.%s is %q, but no orchestrator.provisioner.caBundles entry mounts a file there: the pod would have no such file and the orchestrator exits 78 reading it" $key $f) -}}
{{- end -}}
{{- $named = append $named $f -}}
{{- end -}}
{{- end -}}
{{- range $paths -}}
{{- if not (has . $named) -}}
{{- fail (printf "orchestrator.provisioner.caBundles mounts %q, which neither credentials.caFile nor credentials.serverCaFile names: nothing would read it" .) -}}
{{- end -}}
{{- end -}}
{{- else -}}
{{- if or $prov.kinds (not (empty $prov.forms)) -}}
{{- fail "orchestrator.provisioner.url is empty but kinds or forms are set: nothing is provisioned without a platform to ask" -}}
{{- end -}}
{{- $bundlePaths := list -}}
{{- range $prov.caBundles -}}
{{- if kindIs "map" . -}}
{{- $bundlePaths = append $bundlePaths .path -}}
{{- end -}}
{{- end -}}
{{- if kindIs "map" .Values.orchestrator.ownKeys -}}
{{- range $where := list "vault" "gateway" -}}
{{- $section := index $.Values.orchestrator.ownKeys $where -}}
{{- if and (kindIs "map" $section) $section.caFile (not (has $section.caFile $bundlePaths)) -}}
{{- fail (printf "orchestrator.ownKeys.%s.caFile is %q, but no orchestrator.provisioner.caBundles entry mounts a file there" $where $section.caFile) -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- $projectsCa := "" -}}
{{- if kindIs "map" .Values.orchestrator.projects.gateway -}}
{{- $projectsCa = .Values.orchestrator.projects.gateway.caFile | default "" -}}
{{- end -}}
{{- if and $projectsCa (not (has $projectsCa $bundlePaths)) -}}
{{- fail (printf "orchestrator.projects.gateway.caFile is %q, but no orchestrator.provisioner.caBundles entry mounts a file there" $projectsCa) -}}
{{- end -}}
{{- if $prov.caBundles -}}
{{- /* no platform to ask: the bundles are read by the model keys' vault and gateway and the projects' gateway alone, and every entry must be a file one of them names */ -}}
{{- $ownNamed := list -}}
{{- if $projectsCa -}}
{{- $ownNamed = append $ownNamed $projectsCa -}}
{{- end -}}
{{- if kindIs "map" .Values.orchestrator.ownKeys -}}
{{- range $where := list "vault" "gateway" -}}
{{- $section := index $.Values.orchestrator.ownKeys $where -}}
{{- if and (kindIs "map" $section) $section.caFile -}}
{{- $ownNamed = append $ownNamed $section.caFile -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- range $i, $b := $prov.caBundles -}}
{{- if not (and (kindIs "map" $b) (ne (empty $b.configMap) (empty $b.secret)) (kindIs "string" $b.key) (kindIs "string" $b.path) (hasPrefix "/" $b.path) (not (contains ".." $b.path))) -}}
{{- fail (printf "orchestrator.provisioner.caBundles[%d] must be a map of one of configMap or secret, a key and an absolute path with no '..'" $i) -}}
{{- end -}}
{{- if not (has $b.path $ownNamed) -}}
{{- fail "orchestrator.provisioner.url is empty but caBundles are set: nothing reads them without a platform to ask, unless orchestrator.ownKeys or orchestrator.projects.gateway names the file" -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- /* A person's own `coder` on dac-plane (ADR 0124, docs/api/config/platform/dac-plane.md). On with `surfaceUrl`; the binary must be built with the Cargo
       feature `provisioner-dac-plane` (ORCH_FEATURES), or it exits 78 on the key, which a render cannot see. Every required key is named here, the bearer
       is a file from a Secret (never a value), and the account is the verified `sub`, so the auth is jwt with `sub`. */ -}}
{{- $dac := .Values.orchestrator.dacPlaneProvisioner -}}
{{- if not (kindIs "map" $dac) -}}
{{- fail "orchestrator.dacPlaneProvisioner must be a map" -}}
{{- end -}}
{{- if not (and (kindIs "map" $dac.bearerToken) (kindIs "map" $dac.ca)) -}}
{{- fail "orchestrator.dacPlaneProvisioner.bearerToken and .ca must be maps" -}}
{{- end -}}
{{- range $k := list "surfaceUrl" "a2aUrl" "tenantId" "runtimeProviderId" "environmentProviderId" "role" "instructions" -}}
{{- if not (kindIs "string" (index $dac $k)) -}}
{{- fail (printf "orchestrator.dacPlaneProvisioner.%s must be a string (empty: off or unset)" $k) -}}
{{- end -}}
{{- end -}}
{{- if not (kindIs "slice" $dac.owners) -}}
{{- fail "orchestrator.dacPlaneProvisioner.owners must be a list of owner keys" -}}
{{- end -}}
{{- if $dac.surfaceUrl -}}
{{- range $k := list "surfaceUrl" "a2aUrl" -}}
{{- $u := index $dac $k -}}
{{- if not (regexMatch "^https://[^/@?#\\s]+(/[^?#\\s]*)?$" $u) -}}
{{- fail (printf "orchestrator.dacPlaneProvisioner.%s must be an https URL with a host, no credential, query or fragment (it is required with surfaceUrl), got %q" $k $u) -}}
{{- end -}}
{{- end -}}
{{- range $k := list "tenantId" "runtimeProviderId" "environmentProviderId" -}}
{{- if not (regexMatch "^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$" (index $dac $k)) -}}
{{- fail (printf "orchestrator.dacPlaneProvisioner.%s is required with surfaceUrl and must be a UUID, got %q" $k (index $dac $k)) -}}
{{- end -}}
{{- end -}}
{{- if not $dac.role -}}
{{- fail "orchestrator.dacPlaneProvisioner.role is required with surfaceUrl: the coding agent's purpose" -}}
{{- end -}}
{{- if ne (toString .Values.auth.mode) "jwt" -}}
{{- fail (printf "orchestrator.dacPlaneProvisioner needs auth.mode: jwt, got %q: the account comes from the verified identity" (toString .Values.auth.mode)) -}}
{{- end -}}
{{- if ne (toString .Values.auth.userClaim) "sub" -}}
{{- fail "orchestrator.dacPlaneProvisioner needs auth.userClaim: sub: an agent's account is the person's sub, and a deployment keyed by e-mail has none" -}}
{{- end -}}
{{- $named := false -}}
{{- range .Values.agents -}}
{{- if or (eq (toString .id) "coder") (has "coder" (.aliases | default list)) -}}
{{- $named = true -}}
{{- end -}}
{{- end -}}
{{- if not $named -}}
{{- fail "orchestrator.dacPlaneProvisioner needs an agent in agents whose id or alias is coder: a message to that name is what makes a person's agent" -}}
{{- end -}}
{{- /* The bearer: exactly one source, and it is a Secret or an AWS property, never a value. */ -}}
{{- $b := $dac.bearerToken -}}
{{- range $k := list "existingSecret" "key" "property" -}}
{{- if not (kindIs "string" (index $b $k)) -}}
{{- fail (printf "orchestrator.dacPlaneProvisioner.bearerToken.%s must be a string (a Secret's name, a key or an AWS property: never the bearer)" $k) -}}
{{- end -}}
{{- end -}}
{{- if not (ne (empty $b.existingSecret) (empty $b.property)) -}}
{{- fail "orchestrator.dacPlaneProvisioner.bearerToken needs exactly one of existingSecret (a Secret of the release's namespace) and property (an AWS property of externalSecrets.key): the bearer file has no default and is never a value" -}}
{{- end -}}
{{- if and $b.property (not .Values.externalSecrets.enabled) -}}
{{- fail "orchestrator.dacPlaneProvisioner.bearerToken.property needs externalSecrets.enabled: true; otherwise name the Secret in bearerToken.existingSecret" -}}
{{- end -}}
{{- range $pair := list (list "bearerToken.existingSecret" $b.existingSecret) (list "ca.existingSecret" $dac.ca.existingSecret) -}}
{{- $n := index $pair 1 -}}
{{- if and $n (not (regexMatch "^[a-z0-9]([-a-z0-9.]{0,251}[a-z0-9])?$" $n)) -}}
{{- fail (printf "orchestrator.dacPlaneProvisioner.%s must be a DNS-1123 name, got %q" (index $pair 0) $n) -}}
{{- end -}}
{{- end -}}
{{- range $pair := list (list "bearerToken.key" $b.key $b.existingSecret) (list "ca.key" $dac.ca.key $dac.ca.existingSecret) -}}
{{- if and (index $pair 2) (not (and (kindIs "string" (index $pair 1)) (regexMatch "^[-._a-zA-Z0-9]{1,253}$" (index $pair 1)) (ne (index $pair 1) ".") (ne (index $pair 1) ".."))) -}}
{{- fail (printf "orchestrator.dacPlaneProvisioner.%s must be a key of the Secret (letters, digits, '-', '_' and '.'), got %q" (index $pair 0) (toString (index $pair 1))) -}}
{{- end -}}
{{- end -}}
{{- if not (kindIs "string" $dac.ca.existingSecret) -}}
{{- fail "orchestrator.dacPlaneProvisioner.ca.existingSecret must be a string (empty: no caFile)" -}}
{{- end -}}
{{- /* An owner key is the first 24 lowercase hex digits of the SHA-256 of the normalized subject. Both provisioners on: the owners decide who goes where. */ -}}
{{- range $i, $o := $dac.owners -}}
{{- if not (and (kindIs "string" $o) (regexMatch "^[0-9a-f]{24}$" $o)) -}}
{{- fail (printf "orchestrator.dacPlaneProvisioner.owners[%d] must be 24 lowercase hex digits, got %q" $i (toString $o)) -}}
{{- end -}}
{{- end -}}
{{- if and $prov.url (not $dac.owners) -}}
{{- fail "orchestrator.dacPlaneProvisioner.owners is required when orchestrator.provisioner is on too: the listed owners go to dac-plane and the others to the platform" -}}
{{- end -}}
{{- range $k := list "requestTimeoutSecs" "readyTimeoutSecs" -}}
{{- if or (not (or (kindIs "float64" (index $dac $k)) (kindIs "int" (index $dac $k)) (kindIs "int64" (index $dac $k)))) (lt (int64 (index $dac $k)) 1) -}}
{{- fail (printf "orchestrator.dacPlaneProvisioner.%s must be a whole number of seconds, at least 1, got %v" $k (index $dac $k)) -}}
{{- end -}}
{{- end -}}
{{- else -}}
{{- /* Off: values for a section nothing reads would be ignored silently, so they are refused. */ -}}
{{- if or $dac.a2aUrl $dac.tenantId $dac.runtimeProviderId $dac.environmentProviderId $dac.role $dac.instructions $dac.owners $dac.bearerToken.existingSecret $dac.bearerToken.property $dac.ca.existingSecret -}}
{{- fail "orchestrator.dacPlaneProvisioner.surfaceUrl is empty but other keys are set: nothing is provisioned without a surface to ask" -}}
{{- end -}}
{{- end -}}
{{- /* Where a person's own credentials are kept (ADR 0046): `postgres` (what `userSecrets` turns on) or `openbao`. With `openbao` the address is https (the token
       is sent with every call), the token is an AWS property and not a value, the mount is a path the orchestrator accepts, and `userSecrets` is off (two
       stores for one question). Values for OpenBao beside `postgres` would be ignored silently, so they are refused. */ -}}
{{- $st := .Values.orchestrator.secrets -}}
{{- if not (has (toString $st.store) (list "postgres" "openbao")) -}}
{{- fail (printf "orchestrator.secrets.store must be postgres or openbao, got %q" (toString $st.store)) -}}
{{- end -}}
{{- $bao := $st.openbao -}}
{{- if not (and (kindIs "string" $bao.address) (kindIs "string" $bao.mount) (kindIs "string" $bao.tokenProperty) (kindIs "string" $bao.caSecret)) -}}
{{- fail "orchestrator.secrets.openbao.address, .mount, .tokenProperty and .caSecret must be strings (the token is the AWS property's name, never a value)" -}}
{{- end -}}
{{- if eq (toString $st.store) "openbao" -}}
{{- if not $bao.address -}}
{{- fail "orchestrator.secrets.store openbao needs orchestrator.secrets.openbao.address: the https address of the OpenBao server" -}}
{{- end -}}
{{- if not (regexMatch "^https://[^/@?#\\s]+(/[^?#\\s]*)?$" $bao.address) -}}
{{- fail (printf "orchestrator.secrets.openbao.address must be an https URL with a host, no credential, query or fragment (the token is sent with every call), got %q" $bao.address) -}}
{{- end -}}
{{- if not $bao.tokenProperty -}}
{{- fail "orchestrator.secrets.store openbao needs orchestrator.secrets.openbao.tokenProperty: the AWS property of the OpenBao token" -}}
{{- end -}}
{{- if or (gt (len $bao.mount) 128) (not (regexMatch "^[A-Za-z0-9._-]+(/[A-Za-z0-9._-]+)*$" $bao.mount)) (has "." (splitList "/" $bao.mount)) (has ".." (splitList "/" $bao.mount)) -}}
{{- fail (printf "orchestrator.secrets.openbao.mount must be 1 to 128 characters of A-Z a-z 0-9 . _ - and / between names (no leading or trailing slash, no . or .. name), got %q" $bao.mount) -}}
{{- end -}}
{{- if and $bao.caSecret (not (regexMatch "^[a-z0-9]([-a-z0-9.]{0,251}[a-z0-9])?$" $bao.caSecret)) -}}
{{- fail (printf "orchestrator.secrets.openbao.caSecret must be the name of a Secret of this namespace (lower case letters, digits, - and .), got %q" $bao.caSecret) -}}
{{- end -}}
{{- if .Values.orchestrator.userSecrets.enabled -}}
{{- fail "orchestrator.secrets.store openbao and orchestrator.userSecrets.enabled are two stores for one question: turn userSecrets off (the keys seal the Postgres store, which OpenBao replaces)" -}}
{{- end -}}
{{- else if or $bao.address $bao.tokenProperty $bao.caSecret -}}
{{- fail "orchestrator.secrets.openbao.* is set and orchestrator.secrets.store is postgres: set the store to openbao, or clear them (they would be ignored)" -}}
{{- end -}}
{{- if not (kindIs "bool" .Values.orchestrator.projects.enabled) -}}
{{- fail (printf "orchestrator.projects.enabled must be true or false, got %v" .Values.orchestrator.projects.enabled) -}}
{{- end -}}
{{- if not (kindIs "bool" .Values.orchestrator.memory.enabled) -}}
{{- fail (printf "orchestrator.memory.enabled must be true or false, got %v" .Values.orchestrator.memory.enabled) -}}
{{- end -}}
{{- /* The model gateway that counts a project's work: every call to it is signed with the orchestrator's leaf and names people by their `sub`. */ -}}
{{- $pg := .Values.orchestrator.projects.gateway -}}
{{- if not (or (kindIs "invalid" $pg) (kindIs "map" $pg)) -}}
{{- fail "orchestrator.projects.gateway must be a map (empty: not written)" -}}
{{- end -}}
{{- if $pg -}}
{{- if not .Values.orchestrator.projects.enabled -}}
{{- fail "orchestrator.projects.gateway needs orchestrator.projects.enabled: without it there is no project to count for" -}}
{{- end -}}
{{- if not (and (kindIs "string" $pg.url) (regexMatch "^https?://[^/@?#\\s]+(/[^?#\\s]*)?$" $pg.url)) -}}
{{- fail "orchestrator.projects.gateway.url must be an http:// or https:// URL with a host" -}}
{{- end -}}
{{- if not (and (kindIs "string" $pg.audience) $pg.audience) -}}
{{- fail "orchestrator.projects.gateway.audience is required: it must equal the gateway's identity.signedAgents.audience" -}}
{{- end -}}
{{- if not (include "agentic.leaf" .) -}}
{{- fail "orchestrator.projects.gateway needs orchestrator.leaf.enabled: true: each call to it is signed" -}}
{{- end -}}
{{- if ne (toString .Values.auth.userClaim) "sub" -}}
{{- fail "orchestrator.projects.gateway needs auth.userClaim: sub: the gateway names the owner by it" -}}
{{- end -}}
{{- end -}}
{{- with .Values.orchestrator.projects.lineAgent -}}
{{- if not $.Values.orchestrator.projects.enabled -}}
{{- fail "orchestrator.projects.lineAgent needs orchestrator.projects.enabled: without it nobody has a line" -}}
{{- end -}}
{{- if not (regexMatch "^[a-z0-9][a-z0-9-]{0,62}$" (toString .)) -}}
{{- fail "orchestrator.projects.lineAgent must be an agent id: lower-case letters, digits and `-`, starting with a letter or digit" -}}
{{- end -}}
{{- end -}}
{{- with .Values.orchestrator.projects.documentsEraseUrl -}}
{{- if not $.Values.orchestrator.projects.enabled -}}
{{- fail "orchestrator.projects.documentsEraseUrl needs orchestrator.projects.enabled: without it there is no project" -}}
{{- end -}}
{{- if not $.Values.orchestrator.toolServers.documents.enabled -}}
{{- fail "orchestrator.projects.documentsEraseUrl needs orchestrator.toolServers.documents.enabled: that server keeps the documents" -}}
{{- end -}}
{{- if not (regexMatch "^https?://[^/@?#[:space:]]+(/[^?#[:space:]]*)?$" (toString .)) -}}
{{- fail "orchestrator.projects.documentsEraseUrl must be an http(s) URL with a host and no user name, password, query or fragment" -}}
{{- end -}}
{{- end -}}
{{- if not (kindIs "bool" .Values.orchestrator.killSwitch.enabled) -}}
{{- fail (printf "orchestrator.killSwitch.enabled must be true or false, got %v" .Values.orchestrator.killSwitch.enabled) -}}
{{- end -}}
{{- /* The model relay (ADR 0063): what the orchestrator would refuse at boot. */ -}}
{{- $relay := .Values.orchestrator.modelRelay -}}
{{- if not (kindIs "map" $relay) -}}
{{- fail (printf "orchestrator.modelRelay must be a map with models, got %s" (kindOf $relay)) -}}
{{- end -}}
{{- if $relay -}}
{{- if not $relay.models -}}
{{- fail "orchestrator.modelRelay.models must name at least one model" -}}
{{- end -}}
{{- if not (include "agentic.leaf" .) -}}
{{- fail "orchestrator.modelRelay needs orchestrator.leaf.enabled: true: each call it forwards is signed" -}}
{{- end -}}
{{- if not (has "thread-tools" .Values.orchestrator.surfaces) -}}
{{- fail "orchestrator.modelRelay needs the thread-tools surface: its address and its key are those of the thread tools" -}}
{{- end -}}
{{- if not .Values.orchestrator.tasks.baseUrl -}}
{{- fail "orchestrator.modelRelay needs orchestrator.tasks.baseUrl: it is the model endpoint, named default" -}}
{{- end -}}
{{- end -}}
{{- /* The internal listener of the run routes (ADR 0084 decision 5, card ANR-378): a port a deployment can prepare, and a
policy that never admits the whole namespace by accident. */ -}}
{{- if not (kindIs "bool" .Values.orchestrator.internal.enabled) -}}
{{- fail (printf "orchestrator.internal.enabled must be true or false, got %v" .Values.orchestrator.internal.enabled) -}}
{{- end -}}
{{- if .Values.orchestrator.internal.enabled -}}
{{- if not (and (kindIs "float64" .Values.orchestrator.internal.port) (gt (int .Values.orchestrator.internal.port) 1024) (lt (int .Values.orchestrator.internal.port) 65536)) -}}
{{- fail (printf "orchestrator.internal.port must be a number between 1025 and 65535, got %v" .Values.orchestrator.internal.port) -}}
{{- end -}}
{{- if eq (int .Values.orchestrator.internal.port) 8080 -}}
{{- fail "orchestrator.internal.port must differ from 8080, the public listener" -}}
{{- end -}}
{{- if not (and (kindIs "string" .Values.orchestrator.internal.tokenProperty) .Values.orchestrator.internal.tokenProperty) -}}
{{- fail "orchestrator.internal.tokenProperty is required when the run routes are on: the AWS property of the orchestrator's own token" -}}
{{- end -}}
{{- if not (kindIs "map" .Values.orchestrator.internal.agents) -}}
{{- fail "orchestrator.internal.agents must map an agent id to the AWS property of its token" -}}
{{- end -}}
{{- $seen := list (toString .Values.orchestrator.internal.tokenProperty) -}}
{{- range $agent, $property := .Values.orchestrator.internal.agents -}}
{{- if not (regexMatch "^[a-z0-9][a-z0-9-]{0,62}$" (toString $agent)) -}}
{{- fail (printf "orchestrator.internal.agents has the key %q, which is not an agent id" (toString $agent)) -}}
{{- end -}}
{{- if not (and (kindIs "string" $property) $property) -}}
{{- fail (printf "orchestrator.internal.agents.%s must be the AWS property of the agent's token" (toString $agent)) -}}
{{- end -}}
{{- if has (toString $property) $seen -}}
{{- fail (printf "orchestrator.internal.agents.%s names a token another caller of the run routes already has: each caller has its own" (toString $agent)) -}}
{{- end -}}
{{- $seen = append $seen (toString $property) -}}
{{- end -}}
{{- /* The operator's meter (ADR 0108): answered the person's `sub`, so only a deployment that reads `sub` may run it. */ -}}
{{- if not (kindIs "bool" .Values.orchestrator.internal.meter.enabled) -}}
{{- fail (printf "orchestrator.internal.meter.enabled must be true or false, got %v" .Values.orchestrator.internal.meter.enabled) -}}
{{- end -}}
{{- if .Values.orchestrator.internal.meter.enabled -}}
{{- if ne (toString .Values.auth.userClaim) "sub" -}}
{{- fail (printf "orchestrator.internal.meter.enabled needs auth.userClaim: sub, got %q: the meter is answered the identity provider's sub, never an e-mail address (ADR 0108)" (toString .Values.auth.userClaim)) -}}
{{- end -}}
{{- if not (and (kindIs "string" .Values.orchestrator.internal.meter.tokenProperty) .Values.orchestrator.internal.meter.tokenProperty) -}}
{{- fail "orchestrator.internal.meter.tokenProperty is required when the meter may ask: the AWS property of its token" -}}
{{- end -}}
{{- if has (toString .Values.orchestrator.internal.meter.tokenProperty) $seen -}}
{{- fail "orchestrator.internal.meter.tokenProperty names a token another caller of the run routes already has: each caller has its own" -}}
{{- end -}}
{{- if not (regexMatch "^[a-z0-9]([a-z0-9-]*[a-z0-9])?$" (toString .Values.orchestrator.internal.meter.namespace)) -}}
{{- fail "orchestrator.internal.meter.namespace is required when the meter may reach the run routes, and is a namespace name" -}}
{{- end -}}
{{- if not (kindIs "map" .Values.orchestrator.internal.meter.matchLabels) -}}
{{- fail "orchestrator.internal.meter.matchLabels must be a map of labels" -}}
{{- end -}}
{{- if not .Values.orchestrator.internal.meter.matchLabels -}}
{{- fail "orchestrator.internal.meter.matchLabels is required when the meter may reach the run routes: an empty selector admits every pod of the namespace" -}}
{{- end -}}
{{- $seen = append $seen (toString .Values.orchestrator.internal.meter.tokenProperty) -}}
{{- end -}}
{{- /* The one service that may erase an account by its id (`server.internal.eraser`): the orchestrator refuses it without `account.erase` or with
       people keyed by anything but `sub`. */ -}}
{{- $er := .Values.orchestrator.internal.eraser -}}
{{- if not (kindIs "bool" $er.enabled) -}}
{{- fail (printf "orchestrator.internal.eraser.enabled must be true or false, got %v" $er.enabled) -}}
{{- end -}}
{{- if $er.enabled -}}
{{- if not (include "agentic.accountErase" .) -}}
{{- fail "orchestrator.internal.eraser.enabled needs orchestrator.account.erase.enabled: without the section there is nothing to erase with" -}}
{{- end -}}
{{- if ne (toString .Values.auth.userClaim) "sub" -}}
{{- fail (printf "orchestrator.internal.eraser.enabled needs auth.userClaim: sub, got %q: the service names an account by the identity provider's sub, never by an e-mail address" (toString .Values.auth.userClaim)) -}}
{{- end -}}
{{- if not (and (kindIs "string" $er.tokenProperty) $er.tokenProperty) -}}
{{- fail "orchestrator.internal.eraser.tokenProperty is required when a service may erase an account: the AWS property of its token" -}}
{{- end -}}
{{- if has $er.tokenProperty $seen -}}
{{- fail "orchestrator.internal.eraser.tokenProperty names a token another caller of the internal listener already has: each caller has its own" -}}
{{- end -}}
{{- if not (regexMatch "^[a-z0-9]([a-z0-9-]*[a-z0-9])?$" (toString $er.namespace)) -}}
{{- fail "orchestrator.internal.eraser.namespace is required when a service may erase an account, and is a namespace name" -}}
{{- end -}}
{{- if not (kindIs "map" $er.matchLabels) -}}
{{- fail "orchestrator.internal.eraser.matchLabels must be a map of labels" -}}
{{- end -}}
{{- if not $er.matchLabels -}}
{{- fail "orchestrator.internal.eraser.matchLabels is required when a service may erase an account: an empty selector admits every pod of the namespace" -}}
{{- end -}}
{{- $seen = append $seen $er.tokenProperty -}}
{{- end -}}
{{- /* The one service through which staff block a person (`server.internal.blocker`): the orchestrator refuses it without `killSwitch` or with
       people keyed by anything but `sub`. */ -}}
{{- $bl := .Values.orchestrator.internal.blocker -}}
{{- if not (kindIs "bool" $bl.enabled) -}}
{{- fail (printf "orchestrator.internal.blocker.enabled must be true or false, got %v" $bl.enabled) -}}
{{- end -}}
{{- if $bl.enabled -}}
{{- if not .Values.orchestrator.killSwitch.enabled -}}
{{- fail "orchestrator.internal.blocker.enabled needs orchestrator.killSwitch.enabled: without the switch a block stops nobody" -}}
{{- end -}}
{{- if ne (toString .Values.auth.userClaim) "sub" -}}
{{- fail (printf "orchestrator.internal.blocker.enabled needs auth.userClaim: sub, got %q: the service names a person by the identity provider's sub, never by an e-mail address" (toString .Values.auth.userClaim)) -}}
{{- end -}}
{{- if not (and (kindIs "string" $bl.tokenProperty) $bl.tokenProperty) -}}
{{- fail "orchestrator.internal.blocker.tokenProperty is required when a service may block a person: the AWS property of its token" -}}
{{- end -}}
{{- if has $bl.tokenProperty $seen -}}
{{- fail "orchestrator.internal.blocker.tokenProperty names a token another caller of the internal listener already has: each caller has its own" -}}
{{- end -}}
{{- if not (regexMatch "^[a-z0-9]([a-z0-9-]*[a-z0-9])?$" (toString $bl.namespace)) -}}
{{- fail "orchestrator.internal.blocker.namespace is required when a service may block a person, and is a namespace name" -}}
{{- end -}}
{{- if not (kindIs "map" $bl.matchLabels) -}}
{{- fail "orchestrator.internal.blocker.matchLabels must be a map of labels" -}}
{{- end -}}
{{- if not $bl.matchLabels -}}
{{- fail "orchestrator.internal.blocker.matchLabels is required when a service may block a person: an empty selector admits every pod of the namespace" -}}
{{- end -}}
{{- $seen = append $seen $bl.tokenProperty -}}
{{- end -}}
{{- /* The one service through which support staff list the reports on an answer (`server.internal.reportReader`). It names nobody, so it needs
       no `sub`. */ -}}
{{- $rr := .Values.orchestrator.internal.reportReader -}}
{{- if not (kindIs "bool" $rr.enabled) -}}
{{- fail (printf "orchestrator.internal.reportReader.enabled must be true or false, got %v" $rr.enabled) -}}
{{- end -}}
{{- if $rr.enabled -}}
{{- if not (and (kindIs "string" $rr.tokenProperty) $rr.tokenProperty) -}}
{{- fail "orchestrator.internal.reportReader.tokenProperty is required when a service may list the answer reports: the AWS property of its token" -}}
{{- end -}}
{{- if has $rr.tokenProperty $seen -}}
{{- fail "orchestrator.internal.reportReader.tokenProperty names a token another caller of the internal listener already has: each caller has its own" -}}
{{- end -}}
{{- if not (regexMatch "^[a-z0-9]([a-z0-9-]*[a-z0-9])?$" (toString $rr.namespace)) -}}
{{- fail "orchestrator.internal.reportReader.namespace is required when a service may list the answer reports, and is a namespace name" -}}
{{- end -}}
{{- if not (kindIs "map" $rr.matchLabels) -}}
{{- fail "orchestrator.internal.reportReader.matchLabels must be a map of labels" -}}
{{- end -}}
{{- if not $rr.matchLabels -}}
{{- fail "orchestrator.internal.reportReader.matchLabels is required when a service may list the answer reports: an empty selector admits every pod of the namespace" -}}
{{- end -}}
{{- $seen = append $seen $rr.tokenProperty -}}
{{- end -}}
{{- /* The one service that counts a shared project's work (`server.internal.projectReader`): the orchestrator refuses it without `projects` or
       with people keyed by anything but `sub`. */ -}}
{{- $pr := .Values.orchestrator.internal.projectReader -}}
{{- if not (kindIs "bool" $pr.enabled) -}}
{{- fail (printf "orchestrator.internal.projectReader.enabled must be true or false, got %v" $pr.enabled) -}}
{{- end -}}
{{- if $pr.enabled -}}
{{- if not .Values.orchestrator.projects.enabled -}}
{{- fail "orchestrator.internal.projectReader.enabled needs orchestrator.projects.enabled: without it there is no project to ask about" -}}
{{- end -}}
{{- if ne (toString .Values.auth.userClaim) "sub" -}}
{{- fail (printf "orchestrator.internal.projectReader.enabled needs auth.userClaim: sub, got %q: the service names a person by the identity provider's sub, never by an e-mail address" (toString .Values.auth.userClaim)) -}}
{{- end -}}
{{- if not (and (kindIs "string" $pr.tokenProperty) $pr.tokenProperty) -}}
{{- fail "orchestrator.internal.projectReader.tokenProperty is required when a service may ask about a project's chat: the AWS property of its token" -}}
{{- end -}}
{{- if has $pr.tokenProperty $seen -}}
{{- fail "orchestrator.internal.projectReader.tokenProperty names a token another caller of the internal listener already has: each caller has its own" -}}
{{- end -}}
{{- if not (regexMatch "^[a-z0-9]([a-z0-9-]*[a-z0-9])?$" (toString $pr.namespace)) -}}
{{- fail "orchestrator.internal.projectReader.namespace is required when a service may ask about a project's chat, and is a namespace name" -}}
{{- end -}}
{{- if not (kindIs "map" $pr.matchLabels) -}}
{{- fail "orchestrator.internal.projectReader.matchLabels must be a map of labels" -}}
{{- end -}}
{{- if not $pr.matchLabels -}}
{{- fail "orchestrator.internal.projectReader.matchLabels is required when a service may ask about a project's chat: an empty selector admits every pod of the namespace" -}}
{{- end -}}
{{- end -}}
{{- if .Values.orchestrator.internal.injector.enabled -}}
{{- if ne (toString .Values.auth.userClaim) "sub" -}}
{{- fail (printf "orchestrator.internal.injector.enabled needs auth.userClaim: sub, got %q: the lease names the person's sub as the account, and an e-mail address is refused (422 account_not_opaque) on every call (ADR 0108)" (toString .Values.auth.userClaim)) -}}
{{- end -}}
{{- if not (regexMatch "^[a-z0-9]([a-z0-9-]*[a-z0-9])?$" (toString .Values.orchestrator.internal.injector.namespace)) -}}
{{- fail "orchestrator.internal.injector.namespace is required when the injector may reach the run routes, and is a namespace name" -}}
{{- end -}}
{{- if not (kindIs "map" .Values.orchestrator.internal.injector.matchLabels) -}}
{{- fail "orchestrator.internal.injector.matchLabels must be a map of labels" -}}
{{- end -}}
{{- if not .Values.orchestrator.internal.injector.matchLabels -}}
{{- fail "orchestrator.internal.injector.matchLabels is required when the injector may reach the run routes: an empty selector admits every pod of the namespace" -}}
{{- end -}}
{{- end -}}
{{- else if .Values.orchestrator.internal.injector.enabled -}}
{{- fail "orchestrator.internal.injector.enabled needs orchestrator.internal.enabled" -}}
{{- else if .Values.orchestrator.internal.meter.enabled -}}
{{- fail "orchestrator.internal.meter.enabled needs orchestrator.internal.enabled" -}}
{{- else if .Values.orchestrator.internal.eraser.enabled -}}
{{- fail "orchestrator.internal.eraser.enabled needs orchestrator.internal.enabled" -}}
{{- else if .Values.orchestrator.internal.blocker.enabled -}}
{{- fail "orchestrator.internal.blocker.enabled needs orchestrator.internal.enabled" -}}
{{- else if .Values.orchestrator.internal.reportReader.enabled -}}
{{- fail "orchestrator.internal.reportReader.enabled needs orchestrator.internal.enabled" -}}
{{- else if .Values.orchestrator.internal.projectReader.enabled -}}
{{- fail "orchestrator.internal.projectReader.enabled needs orchestrator.internal.enabled" -}}
{{- end -}}
{{- /* The deployment's own values: no defaults, so a forgotten one is an error. */ -}}
{{- if not .Values.host -}}
{{- fail "host is required: the public hostname, no scheme (for example agentic.servers.segning.pro)" -}}
{{- end -}}
{{- if not (regexMatch "^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$" (toString .Values.host)) -}}
{{- fail (printf "host must be a lower-case DNS name with no scheme, port or path, got %q" (toString .Values.host)) -}}
{{- end -}}
{{- /* Android App Links and iOS Universal Links (ADR 0047). These files bind a public hostname to the production app, so a
missing identity must fail the render rather than silently serve a link another app could claim. */ -}}
{{- if not (kindIs "bool" .Values.mobileAppLinks.enabled) -}}
{{- fail (printf "mobileAppLinks.enabled must be true or false, got %v" .Values.mobileAppLinks.enabled) -}}
{{- end -}}
{{- if .Values.mobileAppLinks.enabled -}}
{{- if not (kindIs "slice" .Values.mobileAppLinks.android.sha256CertFingerprints) -}}
{{- fail "mobileAppLinks.android.sha256CertFingerprints must be a non-empty list of SHA-256 certificate fingerprints" -}}
{{- end -}}
{{- if not .Values.mobileAppLinks.android.sha256CertFingerprints -}}
{{- fail "mobileAppLinks.enabled needs at least one Android release certificate fingerprint" -}}
{{- end -}}
{{- range .Values.mobileAppLinks.android.sha256CertFingerprints -}}
{{- if or (not (kindIs "string" .)) (not (regexMatch "^[A-F0-9]{2}(:[A-F0-9]{2}){31}$" .)) -}}
{{- fail (printf "mobileAppLinks.android.sha256CertFingerprints: %v must be 32 upper-case hexadecimal bytes separated by colons" .) -}}
{{- end -}}
{{- end -}}
{{- if or (not (kindIs "string" .Values.mobileAppLinks.ios.appId)) (not (regexMatch "^[A-Z0-9]{10}\\.com\\.vymalo\\.agentic$" .Values.mobileAppLinks.ios.appId)) -}}
{{- fail "mobileAppLinks.ios.appId must be the ten-character Apple Team ID followed by .com.vymalo.agentic" -}}
{{- end -}}
{{- if not .Values.auth.browser.enabled -}}
{{- fail "mobileAppLinks.enabled needs auth.browser.enabled: mobile apps send DPoP-bound tokens" -}}
{{- end -}}
{{- if not (has "http://tauri.localhost" .Values.orchestrator.cors.allowedOrigins) -}}
{{- fail "mobileAppLinks.enabled needs http://tauri.localhost in orchestrator.cors.allowedOrigins for Android" -}}
{{- end -}}
{{- if not (has "tauri://localhost" .Values.orchestrator.cors.allowedOrigins) -}}
{{- fail "mobileAppLinks.enabled needs tauri://localhost in orchestrator.cors.allowedOrigins for iOS" -}}
{{- end -}}
{{- end -}}
{{- if not .Values.auth.issuer -}}
{{- fail "auth.issuer is required: the OpenID Connect issuer of the realm, for example https://auth.verif.fyi/realms/vymalo" -}}
{{- end -}}
{{- if not (hasPrefix "https://" (toString .Values.auth.issuer)) -}}
{{- fail "auth.issuer must be https: the orchestrator runs in production and refuses a plain http issuer (ADR 0033)" -}}
{{- end -}}
{{- if hasSuffix "/" (toString .Values.auth.issuer) -}}
{{- fail "auth.issuer must not end with a slash: it is compared with `iss` exactly" -}}
{{- end -}}
{{- /* The keys that decide who is calling: https, or plain http to a cluster-local name (the orchestrator's own rule in production, docs/api/config.md). */ -}}
{{- if .Values.auth.jwksUrl -}}
{{- if not (kindIs "string" .Values.auth.jwksUrl) -}}
{{- fail "auth.jwksUrl must be a string" -}}
{{- end -}}
{{- if not (or (hasPrefix "https://" .Values.auth.jwksUrl) (regexMatch "^http://[a-z0-9-]+(\\.[a-z0-9-]+)+\\.svc(\\.cluster\\.local)?(:[0-9]{1,5})?(/[^?#@\\s]*)?$" .Values.auth.jwksUrl)) -}}
{{- fail "auth.jwksUrl must be https, or http to a cluster-local name (<service>.<namespace>.svc or .svc.cluster.local): the orchestrator runs in production and refuses any other plain http address for the issuer's keys" -}}
{{- end -}}
{{- end -}}
{{- if not .Values.auth.clientId -}}
{{- fail "auth.clientId is required: the Keycloak client of oauth2-proxy" -}}
{{- end -}}
{{- /* Calls from the apps (ADR 0047): exact origins, never a wildcard, and only with tokens in the browser (the apps send DPoP). */ -}}
{{- if not (kindIs "slice" .Values.orchestrator.cors.allowedOrigins) -}}
{{- fail "orchestrator.cors.allowedOrigins must be a list of origins" -}}
{{- end -}}
{{- range .Values.orchestrator.cors.allowedOrigins -}}
{{- if or (not (kindIs "string" .)) (not (regexMatch "^[a-z][a-z0-9+.-]*://[a-z0-9.-]+(:[0-9]{1,5})?$" .)) -}}
{{- fail (printf "orchestrator.cors.allowedOrigins: %v is not one exact origin (scheme://host[:port], lower case, no path, no trailing slash, never *)" .) -}}
{{- end -}}
{{- /* What the orchestrator refuses in production (exit 78): http:// off this machine, and a default port a browser never sends. */ -}}
{{- if and (hasPrefix "http://" .) (not (regexMatch "^http://(localhost|127\\.[0-9]{1,3}\\.[0-9]{1,3}\\.[0-9]{1,3}|[a-z0-9.-]+\\.localhost)(:[0-9]{1,5})?$" .)) -}}
{{- fail (printf "orchestrator.cors.allowedOrigins: %v is http:// off this machine; the orchestrator runs in production and takes http:// only for localhost, a loopback address or a name under .localhost (http://tauri.localhost)" .) -}}
{{- end -}}
{{- if or (regexMatch "^http://[^/]+:80$" .) (regexMatch "^https://[^/]+:443$" .) -}}
{{- fail (printf "orchestrator.cors.allowedOrigins: %v names its scheme's default port, which a browser leaves out of Origin: write it without the port" .) -}}
{{- end -}}
{{- end -}}
{{- if and .Values.orchestrator.cors.allowedOrigins (not .Values.auth.browser.enabled) -}}
{{- fail "orchestrator.cors.allowedOrigins needs auth.browser.enabled: the apps call the API with DPoP-bound tokens, which the orchestrator verifies only in browser mode" -}}
{{- end -}}
{{- /* Tokens in the browser (ADR 0054): a real boolean (the string false would be on), and what the web needs to sign in. */ -}}
{{- if not (kindIs "bool" .Values.auth.browser.enabled) -}}
{{- fail (printf "auth.browser.enabled must be true or false, got %v" .Values.auth.browser.enabled) -}}
{{- end -}}
{{- if .Values.auth.browser.enabled -}}
{{- if not .Values.auth.issuer -}}
{{- fail "auth.browser.enabled needs auth.issuer: the web signs in at it and its content security policy names its origin" -}}
{{- end -}}
{{- /* The issuer's origin goes into the web's policy header as it is (WEB_CSP_CONNECT_SRC, web/Caddyfile): one origin, nothing else. */ -}}
{{- if not (regexMatch "^https://[a-z0-9.-]+(:[0-9]{1,5})?$" (include "agentic.issuerOrigin" .)) -}}
{{- fail (printf "auth.issuer's origin %q goes into the web's content security policy (WEB_CSP_CONNECT_SRC): it must be https://host[:port], lower case, with no ;, quote or space" (include "agentic.issuerOrigin" .)) -}}
{{- end -}}
{{- if not .Values.auth.browser.clientId -}}
{{- fail "auth.browser.enabled needs auth.browser.clientId: the public Keycloak client of the web (another-agentic-web)" -}}
{{- end -}}
{{- if or (not (kindIs "string" .Values.auth.browser.scope)) (not (regexMatch "^[A-Za-z0-9_.:/-]+( [A-Za-z0-9_.:/-]+)*$" .Values.auth.browser.scope)) (not (has "openid" (splitList " " .Values.auth.browser.scope))) -}}
{{- fail "auth.browser.scope must be space-separated scope names that include openid, for example: openid email profile offline_access" -}}
{{- end -}}
{{- end -}}
{{- if not .Values.auth.rolesClaim -}}
{{- fail "auth.rolesClaim is required: without roles nobody has any permission" -}}
{{- end -}}
{{- /* Roles: nobody reads or acts on another person's thread (the in-review ADR 0039). */ -}}
{{- if not .Values.auth.roles -}}
{{- fail "auth.roles must name at least one role" -}}
{{- end -}}
{{- range $name, $role := .Values.auth.roles -}}
{{- $scope := $role.scope | default "own" -}}
{{- $any := false -}}
{{- if kindIs "string" $scope -}}
{{- if eq $scope "any" -}}{{- $any = true -}}{{- end -}}
{{- else -}}
{{- if or (eq (toString (get $scope "read")) "any") (eq (toString (get $scope "write")) "any") -}}{{- $any = true -}}{{- end -}}
{{- end -}}
{{- if $any -}}
{{- fail (printf "auth.roles.%s: a scope of `any` is refused: nobody reads or acts on another person's thread (ADR 0039); share it instead" $name) -}}
{{- end -}}
{{- end -}}
{{- /* How a request says who sent it (ADR 0119, amended by ADR 0122): a token, or the identity the platform's edge stamps, trusted on the API
       port that only the edge's pods reach (the NetworkPolicy below), while the agents call a port of their own. The orchestrator refuses
       each of these at start (exit 78); here a bad deploy stops at render instead. Only the modes this chart can serve: no development or
       identity-header mode. */ -}}
{{- $mode := .Values.auth.mode -}}
{{- if not (and (kindIs "string" $mode) (has $mode (list "jwt" "jwt_or_edge" "edge"))) -}}
{{- fail (printf "auth.mode must be jwt, jwt_or_edge or edge, got %v: this chart deploys no development or identity-header mode" $mode) -}}
{{- end -}}
{{- /* A hard cutover (the owner's decision of 2026-12-03): the list of the edge's addresses is gone, and the orchestrator refuses the key. */ -}}
{{- if hasKey .Values.auth "edge" -}}
{{- fail "auth.edge is gone (auth.edge.trustedPeers, ADR 0122): the network decides who reaches the orchestrator. Remove auth.edge, list only the edge's pods in networkPolicy.callers, and turn on orchestrator.agentListener so the agents call a port of their own" -}}
{{- end -}}
{{- if include "agentic.authEdge" . -}}
{{- if .Values.edge.enabled -}}
{{- fail (printf "auth.mode %s needs edge.enabled: false: this chart's Caddy edge does not strip a client's x-edge-* headers, so with it in front a client could write the stamp. The stamp must come from an external edge (another-edge) only: turn this chart's edge off (the BFF-only shape) and name that edge's pods in networkPolicy.callers (ADR 0119)" $mode) -}}
{{- end -}}
{{- if and (has "thread-tools" .Values.orchestrator.surfaces) (not (include "agentic.agentListener" .)) -}}
{{- fail (printf "auth.mode %s needs orchestrator.agentListener.enabled: true while the thread-tools surface is mounted: the agents call the thread tools, and on the port that reads the edge's stamp any of them could write one. The agents' listener gives them a port of their own, which reads no stamp (ADR 0122)" $mode) -}}
{{- end -}}
{{- /* The orchestrator trusts the stamp from the network alone (ADR 0122), so the chart renders an edge mode only with the policy that
       makes that true: the NetworkPolicy on, the API port admitting the platform's edge (`networkPolicy.callers`) and nobody else, and
       every agent on the agents' port. A BFF on the stamp's port could write a stamp; so could a pod listed both as a caller and as an
       agent. */ -}}
{{- if not (eq (toString .Values.networkPolicy.enabled) "true") -}}
{{- fail (printf "auth.mode %s needs networkPolicy.enabled: true: the orchestrator trusts the edge's stamp from the network alone (ADR 0122), so the NetworkPolicy that admits only the edge's pods to the API port must be rendered" $mode) -}}
{{- end -}}
{{- if include "agentic.bff" . -}}
{{- fail (printf "auth.mode %s refuses networkPolicy.bff: on the port that reads the edge's stamp any caller could write one. Name only the platform's edge's pods, in networkPolicy.callers (ADR 0122)" $mode) -}}
{{- end -}}
{{- /* With the edge off, the rule above already needs a caller: with no BFF, that is `networkPolicy.callers`, the edge's pods. */ -}}
{{- range $i, $c := .Values.networkPolicy.callers -}}
{{- range $j, $a := $.Values.networkPolicy.agentCallers -}}
{{- if and (eq (toString $c.namespace) (toString ($a.namespace | default $.Release.Namespace))) (eq (toJson $c.matchLabels) (toJson $a.matchLabels)) -}}
{{- fail (printf "networkPolicy.callers[%d] is also networkPolicy.agentCallers[%d]: with auth.mode %s a pod is either the edge (the API port, which reads the stamp) or an agent (the agents' port), never both (ADR 0122)" $i $j $mode) -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- if and (eq $mode "jwt_or_edge") (ne (toString .Values.auth.userClaim) "sub") -}}
{{- fail (printf "auth.mode jwt_or_edge needs auth.userClaim: sub, got %q: the edge names a person by the provider's sub, and a token that named them by another claim would make one person two owners (ADR 0119)" (toString .Values.auth.userClaim)) -}}
{{- end -}}
{{- end -}}
{{- /* The agents' listener (ADR 0122): the thread tools on a port of their own, which the agents' pods alone reach. */ -}}
{{- $agentListener := .Values.orchestrator.agentListener -}}
{{- if not (kindIs "map" $agentListener) -}}
{{- fail (printf "orchestrator.agentListener must be a map with enabled and port, got %s" (kindOf $agentListener)) -}}
{{- end -}}
{{- if not (kindIs "bool" $agentListener.enabled) -}}
{{- fail (printf "orchestrator.agentListener.enabled must be true or false, got %v" $agentListener.enabled) -}}
{{- end -}}
{{- $agentTls := $agentListener.tls | default dict -}}
{{- if not (kindIs "map" $agentTls) -}}
{{- fail (printf "orchestrator.agentListener.tls must be a map with secretName, got %s" (kindOf $agentTls)) -}}
{{- end -}}
{{- if and (hasKey $agentTls "secretName") (not (kindIs "string" $agentTls.secretName)) -}}
{{- fail (printf "orchestrator.agentListener.tls.secretName must be a text, got %v" $agentTls.secretName) -}}
{{- end -}}
{{- if and $agentTls.secretName (not (include "agentic.agentListener" .)) -}}
{{- fail "orchestrator.agentListener.tls.secretName needs orchestrator.agentListener.enabled: true: the certificate is the agents' listener's, and without that listener nothing would present it" -}}
{{- end -}}
{{- $verify := $agentListener.verify | default dict -}}
{{- if not (kindIs "map" $verify) -}}
{{- fail (printf "orchestrator.agentListener.verify must be a map, got %s" (kindOf $verify)) -}}
{{- end -}}
{{- if and (eq (toString $verify.enabled) "true") (not (include "agentic.agentListener" .)) -}}
{{- fail "orchestrator.agentListener.verify.enabled needs orchestrator.agentListener.enabled: true: it checks the agents' signatures on that listener" -}}
{{- end -}}
{{- if include "agentic.agentListener.verify" . -}}
{{- $url := $verify.redisUrlSecret | default dict -}}
{{- if or (not $url.name) (not $url.key) -}}
{{- fail "orchestrator.agentListener.verify.redisUrlSecret.name and .key are required with verify.enabled: the Secret that holds the identity provider's Redis URL (never a value in this chart)" -}}
{{- end -}}
{{- $keys := $verify.idpKeys | default list -}}
{{- if or (not (kindIs "slice" $keys)) (lt (len $keys) 1) (gt (len $keys) 4) -}}
{{- fail "orchestrator.agentListener.verify.idpKeys must be 1 to 4 Ed25519 public keys of the identity provider (43 characters of base64url each)" -}}
{{- end -}}
{{- range $keys -}}
{{- if not (regexMatch "^[A-Za-z0-9_-]{43}$" (toString .)) -}}
{{- fail "orchestrator.agentListener.verify.idpKeys: each key is 32 bytes in base64url without padding (43 characters)" -}}
{{- end -}}
{{- end -}}
{{- if not (kindIs "bool" $verify.cluster) -}}
{{- fail "orchestrator.agentListener.verify.cluster must be true or false" -}}
{{- end -}}
{{- $ca := $verify.caConfigMap | default dict -}}
{{- if and $ca.name (not (regexMatch "^[-._a-zA-Z0-9]{1,253}$" (toString $ca.key))) -}}
{{- fail "orchestrator.agentListener.verify.caConfigMap.key must be a ConfigMap key (letters, digits, -, _ and .)" -}}
{{- end -}}
{{- end -}}
{{- if include "agentic.agentListener" . -}}
{{- $agentPort := $agentListener.port -}}
{{- if not (and (or (kindIs "int" $agentPort) (kindIs "int64" $agentPort) (kindIs "float64" $agentPort)) (eq (float64 $agentPort) (float64 (int $agentPort))) (ge (int $agentPort) 1) (le (int $agentPort) 65535)) -}}
{{- fail (printf "orchestrator.agentListener.port must be a port number from 1 to 65535, got %v" $agentPort) -}}
{{- end -}}
{{- if eq (int $agentPort) 8080 -}}
{{- fail "orchestrator.agentListener.port must not be 8080: that is the API's port, and the agents' listener is the port the edge never reaches" -}}
{{- end -}}
{{- if and .Values.orchestrator.internal.enabled (eq (int $agentPort) (int .Values.orchestrator.internal.port)) -}}
{{- fail (printf "orchestrator.agentListener.port must not be orchestrator.internal.port (%d): one process cannot serve two listeners on one port" (int $agentPort)) -}}
{{- end -}}
{{- if not (has "thread-tools" .Values.orchestrator.surfaces) -}}
{{- fail "orchestrator.agentListener.enabled needs the thread-tools surface in orchestrator.surfaces: the agents' listener serves the thread tools and nothing else (the orchestrator refuses a listener that serves nothing)" -}}
{{- end -}}
{{- end -}}
{{- /* `networkPolicy.orchestratorFrom` named pods by labels in this namespace only, beside the edge on the API's port. The agents' pods are
       now `networkPolicy.agentCallers`, on the agents' port when it is on: the old key is refused, so no deployment keeps an agent on
       the port that reads the edge's stamp by accident. */ -}}
{{- if hasKey .Values.networkPolicy "orchestratorFrom" -}}
{{- fail "networkPolicy.orchestratorFrom is gone: list the agents' pods in networkPolicy.agentCallers ({ namespace, matchLabels }; namespace defaults to the release's). With orchestrator.agentListener on they reach the agents' port only (ADR 0122)" -}}
{{- end -}}
{{- $agentCallers := .Values.networkPolicy.agentCallers -}}
{{- if not (kindIs "slice" $agentCallers) -}}
{{- fail (printf "networkPolicy.agentCallers must be a list of { namespace, matchLabels }, got %s" (kindOf $agentCallers)) -}}
{{- end -}}
{{- range $i, $c := $agentCallers -}}
{{- if not (kindIs "map" $c) -}}
{{- fail (printf "networkPolicy.agentCallers[%d] must be a map with matchLabels and an optional namespace, got %s" $i (kindOf $c)) -}}
{{- end -}}
{{- range $k, $_ := $c -}}
{{- if not (has $k (list "namespace" "matchLabels")) -}}
{{- fail (printf "networkPolicy.agentCallers[%d].%s is not a setting: namespace or matchLabels" $i $k) -}}
{{- end -}}
{{- end -}}
{{- if not (and (kindIs "map" $c.matchLabels) $c.matchLabels) -}}
{{- fail (printf "networkPolicy.agentCallers[%d].matchLabels must name at least one label: an empty selector admits every pod of the namespace" $i) -}}
{{- end -}}
{{- if and (hasKey $c "namespace") (not (and (kindIs "string" $c.namespace) (regexMatch "^[a-z0-9]([-a-z0-9]*[a-z0-9])?$" $c.namespace))) -}}
{{- fail (printf "networkPolicy.agentCallers[%d].namespace must be a Kubernetes namespace name (lower-case letters, digits and -, a letter or a digit at both ends), or left out for the release's own, got %v" $i $c.namespace) -}}
{{- end -}}
{{- end -}}
{{- /* The default role is every person's whose credential names no role of auth.roles; with an edge mode, every person the edge verified, since the
       edge stamps no roles yet. The orchestrator refuses a default role that holds admin with an edge mode; this chart refuses it with any mode. */ -}}
{{- /* `auth.followRoles.maxAgeHours`: null, or a whole number of hours, 1 to 720. The orchestrator checks the same range; it also needs
       `auth.jwt.rolesClaim`, which `auth.mode: edge` does not write. */ -}}
{{- $followAge := .Values.auth.followRoles.maxAgeHours -}}
{{- if not (kindIs "invalid" $followAge) -}}
{{- if not (regexMatch "^[1-9][0-9]{0,2}$" (toString $followAge)) -}}
{{- fail (printf "auth.followRoles.maxAgeHours must be null or a whole number of hours, 1 to 720, got %v" $followAge) -}}
{{- end -}}
{{- if gt (int $followAge) 720 -}}
{{- fail (printf "auth.followRoles.maxAgeHours must be 1 to 720 hours, got %v" $followAge) -}}
{{- end -}}
{{- if eq (toString .Values.auth.mode) "edge" -}}
{{- fail "auth.followRoles needs a mode that reads tokens (auth.mode jwt or jwt_or_edge): with auth.mode edge the orchestrator has no auth.jwt.rolesClaim and refuses the section" -}}
{{- end -}}
{{- end -}}
{{- $defaultRole := .Values.auth.defaultRole -}}
{{- if not (kindIs "invalid" $defaultRole) -}}
{{- if or (not (kindIs "string" $defaultRole)) (not $defaultRole) -}}
{{- fail (printf "auth.defaultRole must be null or the name of a role of auth.roles, got %v" $defaultRole) -}}
{{- end -}}
{{- if not (hasKey .Values.auth.roles $defaultRole) -}}
{{- fail (printf "auth.defaultRole: %q is not a role of auth.roles" $defaultRole) -}}
{{- end -}}
{{- if has "admin" ((get .Values.auth.roles $defaultRole).permissions | default list) -}}
{{- fail (printf "auth.defaultRole: %q holds admin: the default role is every person's whose credential names no role (with an edge mode, every person the edge verified, ADR 0119), and admin is never given by default" $defaultRole) -}}
{{- end -}}
{{- end -}}
{{- /* The GitHub link (ADR 0064, `links.github`): the rules of the orchestrator's own configuration check, so a bad value is found at render and not as an exit 78 at start. */ -}}
{{- $lg := .Values.orchestrator.links.github -}}
{{- if not (kindIs "bool" $lg.enabled) -}}
{{- fail (printf "orchestrator.links.github.enabled must be true or false, got %v" $lg.enabled) -}}
{{- end -}}
{{- if $lg.enabled -}}
{{- if not (or (include "agentic.userSecrets" .) (include "agentic.secrets.openbao" .)) -}}
{{- fail "orchestrator.links.github needs the secrets section (orchestrator.userSecrets.enabled, or orchestrator.secrets.store: openbao): the tokens of a linked account are kept sealed there" -}}
{{- end -}}
{{- if not (and (kindIs "string" $lg.clientId) (regexMatch "^[^[:space:][:cntrl:]]{1,128}$" $lg.clientId)) -}}
{{- fail "orchestrator.links.github.clientId must be 1 to 128 characters, none a space or a control character" -}}
{{- end -}}
{{- if and .Values.externalSecrets.enabled (not $lg.clientSecretProperty) -}}
{{- fail "orchestrator.links.github needs clientSecretProperty: the property of the AWS secret that holds the GitHub App's client secret" -}}
{{- end -}}
{{- range $k := list "webUrl" "apiUrl" -}}
{{- $u := index $lg $k -}}
{{- if not (kindIs "invalid" $u) -}}
{{- if not (and (kindIs "string" $u) (regexMatch "^https?://[^/?#@[:space:]]+(/[^?#[:space:]]*[^/?#[:space:]])?$" $u)) -}}
{{- fail (printf "orchestrator.links.github.%s must be an http:// or https:// URL with a host, without credentials, query, fragment or trailing slash, got %v" $k $u) -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- if or (not (kindIs "slice" $lg.redirectUris)) (lt (len $lg.redirectUris) 1) (gt (len $lg.redirectUris) 8) -}}
{{- fail "orchestrator.links.github.redirectUris must be a list of 1 to 8 addresses" -}}
{{- end -}}
{{- range $i, $uri := $lg.redirectUris -}}
{{- if not (and (kindIs "string" $uri) (le (len $uri) 2048) (or (regexMatch "^https://[^/?#@[:space:]]+(/[^#[:space:]]*)?$" $uri) (regexMatch "^http://(127\\.0\\.0\\.1|\\[::1\\]):[1-9][0-9]*(/[^#[:space:]]*)?$" $uri))) -}}
{{- fail (printf "orchestrator.links.github.redirectUris[%d] must be an https URL, or an http URL on 127.0.0.1 or [::1] with a port, with no credentials or fragment, got %v" $i $uri) -}}
{{- end -}}
{{- end -}}
{{- if ne (len ($lg.redirectUris | uniq)) (len $lg.redirectUris) -}}
{{- fail "orchestrator.links.github.redirectUris lists an address twice" -}}
{{- end -}}
{{- include "agentic.checkWhole" (dict "name" "orchestrator.links.github.leaseTtlSecs" "value" (ternary 600 $lg.leaseTtlSecs (kindIs "invalid" $lg.leaseTtlSecs)) "min" 60 "max" 3600) -}}
{{- include "agentic.checkWhole" (dict "name" "orchestrator.links.github.leaseRenewMaxSecs" "value" (ternary 14400 $lg.leaseRenewMaxSecs (kindIs "invalid" $lg.leaseRenewMaxSecs)) "min" 0 "max" 86400) -}}
{{- include "agentic.checkWhole" (dict "name" "orchestrator.links.github.leaseRatePerMinute" "value" (ternary 30 $lg.leaseRatePerMinute (kindIs "invalid" $lg.leaseRatePerMinute)) "min" 1 "max" 600) -}}
{{- $lrl := $lg.leaseRateLimit -}}
{{- $be := include "agentic.links.backend" . -}}
{{- if not (has $be (list "memory" "postgres" "redis")) -}}
{{- fail (printf "orchestrator.links.github.leaseRateLimit.backend must be memory, postgres or redis (or empty: postgres with several replicas, else memory), got %q" $be) -}}
{{- end -}}
{{- if eq $be "redis" -}}
{{- if and .Values.externalSecrets.enabled (not $lrl.redis.urlProperty) -}}
{{- fail "orchestrator.links.github.leaseRateLimit.backend redis needs redis.urlProperty: the property of the AWS secret that holds the Redis URL" -}}
{{- end -}}
{{- if not (kindIs "bool" $lrl.redis.cluster) -}}
{{- fail (printf "orchestrator.links.github.leaseRateLimit.redis.cluster must be true or false, got %v" $lrl.redis.cluster) -}}
{{- end -}}
{{- if and (not (kindIs "invalid" $lrl.redis.prefix)) (not (and (kindIs "string" $lrl.redis.prefix) (regexMatch "^[^[:space:][:cntrl:]{}]{1,100}$" $lrl.redis.prefix))) -}}
{{- fail "orchestrator.links.github.leaseRateLimit.redis.prefix must be 1 to 100 characters with no space, control character or brace" -}}
{{- end -}}
{{- if $lrl.redis.caConfigMap.name -}}
{{- if not (regexMatch "^[a-z0-9]([-a-z0-9.]*[a-z0-9])?$" (toString $lrl.redis.caConfigMap.name)) -}}
{{- fail "orchestrator.links.github.leaseRateLimit.redis.caConfigMap.name must be a ConfigMap name" -}}
{{- end -}}
{{- if not (regexMatch "^[-._a-zA-Z0-9]{1,253}$" (toString $lrl.redis.caConfigMap.key)) -}}
{{- fail "orchestrator.links.github.leaseRateLimit.redis.caConfigMap.key must be a ConfigMap key (letters, digits, -, _ and .)" -}}
{{- end -}}
{{- end -}}
{{- else if or $lrl.redis.urlProperty $lrl.redis.cluster (not (kindIs "invalid" $lrl.redis.prefix)) $lrl.redis.caConfigMap.name -}}
{{- fail "orchestrator.links.github.leaseRateLimit.redis only goes with backend redis: take it out, or set the backend (the orchestrator refuses it)" -}}
{{- end -}}
{{- if and (eq $be "memory") (kindIs "string" $lrl.backend) $lrl.backend (gt (int .Values.orchestrator.replicas) 1) -}}
{{- fail "orchestrator.links.github.leaseRateLimit.backend memory needs orchestrator.replicas 1: each replica would count for itself, so the limit would be the rate times the replicas. Use postgres or redis, or leave the backend empty" -}}
{{- end -}}
{{- end -}}
{{- /* `account.erase` (ADR 0098): the rules of the orchestrator's own check, so a bad value is found at render and not as an exit 78 at start. */ -}}
{{- $ae := .Values.orchestrator.account.erase -}}
{{- if not (kindIs "bool" $ae.enabled) -}}
{{- fail (printf "orchestrator.account.erase.enabled must be true or false, got %v" $ae.enabled) -}}
{{- end -}}
{{- if $ae.enabled -}}
{{- if not .Values.externalSecrets.enabled -}}
{{- fail "orchestrator.account.erase needs externalSecrets.enabled: the key of the pseudonyms is a property of the AWS secret" -}}
{{- end -}}
{{- if not (and (kindIs "string" $ae.pseudonymKeyProperty) $ae.pseudonymKeyProperty) -}}
{{- fail "orchestrator.account.erase needs pseudonymKeyProperty: the property of the AWS secret that holds the key the counts of an erased person are kept under" -}}
{{- end -}}
{{- if not (kindIs "invalid" $ae.keepDays) -}}
{{- include "agentic.checkWhole" (dict "name" "orchestrator.account.erase.keepDays" "value" $ae.keepDays "min" 1 "max" 36500) -}}
{{- end -}}
{{- if not (and (kindIs "string" $ae.identityNote) (regexMatch "^[^[:cntrl:]]{0,500}$" $ae.identityNote)) -}}
{{- fail "orchestrator.account.erase.identityNote must be at most 500 characters of plain text on one line" -}}
{{- end -}}
{{- end -}}
{{- /* `signup` (docs/api/signup.md): the rules of the orchestrator's own check, so a bad value is found at render and not as an exit 78 at start. */ -}}
{{- $su := .Values.orchestrator.signup -}}
{{- if not (kindIs "bool" $su.enabled) -}}
{{- fail (printf "orchestrator.signup.enabled must be true or false, got %v" $su.enabled) -}}
{{- end -}}
{{- if $su.enabled -}}
{{- if not (has (toString $su.mode) (list "verify" "invite_only")) -}}
{{- fail (printf "orchestrator.signup.mode must be verify or invite_only, got %v" $su.mode) -}}
{{- end -}}
{{- if and (eq (toString $su.mode) "verify") (not $su.hook.url) -}}
{{- fail "orchestrator.signup.mode verify needs orchestrator.signup.hook.url: the hook is what says who may start a first run" -}}
{{- end -}}
{{- if and (eq (toString $su.mode) "invite_only") (or (eq (toString .Values.auth.userClaim) "sub") (eq (toString .Values.auth.mode) "edge")) -}}
{{- fail "orchestrator.signup.mode invite_only needs people named by their e-mail address, not auth.userClaim: sub or the edge: an invitation is for an address" -}}
{{- end -}}
{{- if not (kindIs "invalid" $su.inviteDays) -}}
{{- include "agentic.checkWhole" (dict "name" "orchestrator.signup.inviteDays" "value" $su.inviteDays "min" 1 "max" 90) -}}
{{- end -}}
{{- if $su.hook.url -}}
{{- if not (regexMatch "^https://[^/?#@[:space:]]+([/?][^#[:space:]]*)?$" (toString $su.hook.url)) -}}
{{- fail (printf "orchestrator.signup.hook.url must be an https URL with a host, no user name or password and no fragment, got %v" $su.hook.url) -}}
{{- end -}}
{{- if not .Values.externalSecrets.enabled -}}
{{- fail "orchestrator.signup.hook needs externalSecrets.enabled: its secret is a property of the AWS secret" -}}
{{- end -}}
{{- if not (and (kindIs "string" $su.hook.secretProperty) $su.hook.secretProperty) -}}
{{- fail "orchestrator.signup.hook needs secretProperty: the property of the AWS secret that holds what the question is signed with" -}}
{{- end -}}
{{- if not (kindIs "invalid" $su.hook.timeoutMs) -}}
{{- include "agentic.checkWhole" (dict "name" "orchestrator.signup.hook.timeoutMs" "value" $su.hook.timeoutMs "min" 100 "max" 10000) -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- /* `person` (ADR 0064): the rules of the orchestrator's own check. Every key is a property of the AWS secret, never a value. */ -}}
{{- $pe := .Values.orchestrator.person -}}
{{- if not (kindIs "bool" $pe.enabled) -}}
{{- fail (printf "orchestrator.person.enabled must be true or false, got %v" $pe.enabled) -}}
{{- end -}}
{{- if $pe.enabled -}}
{{- if not .Values.externalSecrets.enabled -}}
{{- fail "orchestrator.person needs externalSecrets.enabled: its keys are properties of the AWS secret, mounted as files" -}}
{{- end -}}
{{- if not $pe.subjectKeyProperty -}}
{{- fail "orchestrator.person needs subjectKeyProperty: the property of the AWS secret that holds the key the pseudonym is derived with" -}}
{{- end -}}
{{- $pi := default "https://x.invalid" $pe.issuer -}}
{{- if not (regexMatch "^https?://[^/?#@[:space:]]+(/[^?#[:space:]]*[^/?#[:space:]])?$" (toString $pi)) -}}
{{- fail (printf "orchestrator.person.issuer must be an http:// or https:// URL with a host, without credentials, query, fragment or trailing slash, got %v" $pi) -}}
{{- end -}}
{{- if not (kindIs "invalid" $pe.assertionTtlSecs) -}}
{{- include "agentic.checkWhole" (dict "name" "orchestrator.person.assertionTtlSecs" "value" $pe.assertionTtlSecs "min" 60 "max" 3600) -}}
{{- end -}}
{{- $pks := default list $pe.signing.keys -}}
{{- if or (not (kindIs "slice" $pks)) (lt (len $pks) 1) (gt (len $pks) 8) -}}
{{- fail "orchestrator.person.signing.keys must be a list of 1 to 8 { id, property }" -}}
{{- end -}}
{{- $pids := list -}}
{{- range $i, $k := $pks -}}
{{- if not (and (kindIs "map" $k) (kindIs "string" $k.id) (regexMatch "^[A-Za-z0-9._-]{1,64}$" $k.id) $k.property) -}}
{{- fail (printf "orchestrator.person.signing.keys[%d] needs an id of 1 to 64 characters of A-Z, a-z, 0-9, . _ and -, and a property" $i) -}}
{{- end -}}
{{- $pids = append $pids $k.id -}}
{{- end -}}
{{- if ne (len ($pids | uniq)) (len $pids) -}}
{{- fail "orchestrator.person.signing.keys lists an id twice" -}}
{{- end -}}
{{- if not (has $pe.signing.current $pids) -}}
{{- fail "orchestrator.person.signing.current must name the id of one of signing.keys" -}}
{{- end -}}
{{- $aids := list -}}
{{- range $.Values.agents -}}
{{- $aids = append $aids (toString .id) -}}
{{- end -}}
{{- range $id, $a := $pe.agents -}}
{{- if not (regexMatch "^[A-Za-z0-9._-]{1,64}$" (toString $id)) -}}
{{- fail (printf "orchestrator.person.agents: the id %q must be 1 to 64 characters of A-Z, a-z, 0-9, . _ and -" (toString $id)) -}}
{{- end -}}
{{- if not (has (toString $id) $aids) -}}
{{- fail (printf "orchestrator.person.agents.%s is not one of the chart's agents (%s): name the id of an entry of `agents`, or take it out" (toString $id) (join ", " $aids)) -}}
{{- end -}}
{{- $cl := default list $a.claims -}}
{{- if not (kindIs "slice" $cl) -}}
{{- fail (printf "orchestrator.person.agents.%s.claims must be a list" (toString $id)) -}}
{{- end -}}
{{- range $cl -}}
{{- if ne (toString .) "github" -}}
{{- fail (printf "orchestrator.person.agents.%s.claims: %q is not a claim (today only github)" (toString $id) (toString .)) -}}
{{- end -}}
{{- end -}}
{{- if ne (len ($cl | uniq)) (len $cl) -}}
{{- fail (printf "orchestrator.person.agents.%s.claims lists a claim twice" (toString $id)) -}}
{{- end -}}
{{- if and $a.leaseKeyProperty (not $lg.enabled) -}}
{{- fail (printf "orchestrator.person.agents.%s.leaseKeyProperty needs orchestrator.links.github.enabled: a lease is of the token a person linked there" (toString $id)) -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- /* Sharing: a closed set of modes, the roles it names exist, and a key that would do nothing is refused (as the orchestrator does). */ -}}
{{- if not (has (toString .Values.sharing.mode) (list "disabled" "internal" "public")) -}}
{{- fail (printf "sharing.mode must be disabled, internal or public, got %q" (toString .Values.sharing.mode)) -}}
{{- end -}}
{{- if include "agentic.sharing" . -}}
{{- if not .Values.sharing.roles -}}
{{- fail "sharing.roles must name at least one role of auth.roles: with none, nobody holds thread.share and nobody could make a link" -}}
{{- end -}}
{{- range $name := .Values.sharing.roles -}}
{{- if not (hasKey $.Values.auth.roles (toString $name)) -}}
{{- fail (printf "sharing.roles: %q is not a role of auth.roles" (toString $name)) -}}
{{- end -}}
{{- end -}}
{{- if and .Values.externalSecrets.enabled (not .Values.externalSecrets.properties.sharingSecret) -}}
{{- fail "sharing.mode needs externalSecrets.properties.sharingSecret: the property of the AWS secret that holds the HMAC key of the share links (sharing_secret)" -}}
{{- end -}}
{{- end -}}
{{- /* `sharing.rateLimit`: the rules of `links.github.leaseRateLimit`, and only with `mode: public` (the orchestrator refuses it otherwise). */ -}}
{{- $srl := .Values.sharing.rateLimit -}}
{{- $sbe := include "agentic.sharing.backend" . -}}
{{- if not (has $sbe (list "" "memory" "postgres" "redis")) -}}
{{- fail (printf "sharing.rateLimit.backend must be memory, postgres or redis (or empty), got %q" $sbe) -}}
{{- end -}}
{{- if and $sbe (not (include "agentic.sharing.public" .)) -}}
{{- fail "sharing.rateLimit.backend only applies with sharing.mode public (the orchestrator refuses a key that does nothing)" -}}
{{- end -}}
{{- if eq $sbe "redis" -}}
{{- if and .Values.externalSecrets.enabled (not $srl.redis.urlProperty) -}}
{{- fail "sharing.rateLimit.backend redis needs redis.urlProperty: the property of the AWS secret that holds the Redis URL" -}}
{{- end -}}
{{- if not (kindIs "bool" $srl.redis.cluster) -}}
{{- fail (printf "sharing.rateLimit.redis.cluster must be true or false, got %v" $srl.redis.cluster) -}}
{{- end -}}
{{- if and (not (kindIs "invalid" $srl.redis.prefix)) (not (and (kindIs "string" $srl.redis.prefix) (regexMatch "^[^[:space:][:cntrl:]{}]{1,100}$" $srl.redis.prefix))) -}}
{{- fail "sharing.rateLimit.redis.prefix must be 1 to 100 characters with no space, control character or brace" -}}
{{- end -}}
{{- if $srl.redis.caConfigMap.name -}}
{{- if not (regexMatch "^[a-z0-9]([-a-z0-9.]*[a-z0-9])?$" (toString $srl.redis.caConfigMap.name)) -}}
{{- fail "sharing.rateLimit.redis.caConfigMap.name must be a ConfigMap name" -}}
{{- end -}}
{{- if not (regexMatch "^[-._a-zA-Z0-9]{1,253}$" (toString $srl.redis.caConfigMap.key)) -}}
{{- fail "sharing.rateLimit.redis.caConfigMap.key must be a ConfigMap key (letters, digits, -, _ and .)" -}}
{{- end -}}
{{- end -}}
{{- else if or $srl.redis.urlProperty $srl.redis.cluster (not (kindIs "invalid" $srl.redis.prefix)) $srl.redis.caConfigMap.name -}}
{{- fail "sharing.rateLimit.redis only goes with backend redis: take it out, or set the backend (the orchestrator refuses it)" -}}
{{- end -}}
{{- if and (not (include "agentic.sharing.public" .)) (or .Values.sharing.public.stepIo .Values.sharing.public.files) -}}
{{- fail "sharing.public.stepIo and sharing.public.files only apply with sharing.mode public (the orchestrator refuses a key that does nothing)" -}}
{{- end -}}
{{- /* The limit per client address at the Ingress (issue #284): a closed boolean, an Ingress to name the middleware on, and numbers Traefik would take
       but that mean nothing here (0 is "no limit" to Traefik, which would leave the key on and the limit off). The numbers are checked whether or not the
       limit is on, so a wrong one is found when it is written and not the day it is turned on. */ -}}
{{- $rl := .Values.ingress.rateLimit -}}
{{- if not (kindIs "bool" $rl.enabled) -}}
{{- fail (printf "ingress.rateLimit.enabled must be true or false, got %v" $rl.enabled) -}}
{{- end -}}
{{- include "agentic.checkWhole" (dict "name" "ingress.rateLimit.average" "value" $rl.average "min" 1 "max" 1000000) -}}
{{- include "agentic.checkWhole" (dict "name" "ingress.rateLimit.burst" "value" $rl.burst "min" 1 "max" 1000000) -}}
{{- include "agentic.checkWhole" (dict "name" "ingress.rateLimit.sourceDepth" "value" $rl.sourceDepth "min" 0 "max" 5) -}}
{{- if or (not (kindIs "string" $rl.period)) (not (regexMatch "^[0-9]+(ms|s|m|h)$" $rl.period)) (regexMatch "^0+[a-z]+$" $rl.period) -}}
{{- fail (printf "ingress.rateLimit.period must be a whole number above zero and a unit (ms, s, m or h), for example 1s, 500ms or 1m, got %v" $rl.period) -}}
{{- end -}}
{{- if and $rl.enabled (not .Values.ingress.enabled) -}}
{{- fail "ingress.rateLimit.enabled needs ingress.enabled: the limit is a middleware named on the chart's own Ingress, and without the Ingress nothing would use it" -}}
{{- end -}}
{{- $mwKey := "traefik.ingress.kubernetes.io/router.middlewares" -}}
{{- if and $rl.enabled (hasKey (default dict .Values.ingress.annotations) $mwKey) (not (kindIs "string" (get .Values.ingress.annotations $mwKey))) -}}
{{- fail (printf "ingress.annotations: %s must be a string, a comma-separated list of <namespace>-<name>@kubernetescrd, got %s" $mwKey (kindOf (get .Values.ingress.annotations $mwKey))) -}}
{{- end -}}
{{- /* The keys of the stored secrets (ADR 0046, slice 3): a closed boolean, and when on a list of keys that the orchestrator would accept, each from a property of
       its own (a key read twice is a rotation that rotates nothing), with a current key that is one of them. The orchestrator checks the same, but at the first sync. */ -}}
{{- $us := .Values.orchestrator.userSecrets -}}
{{- if not (kindIs "bool" $us.enabled) -}}
{{- fail (printf "orchestrator.userSecrets.enabled must be true or false, got %q of type %s" (toString $us.enabled) (kindOf $us.enabled)) -}}
{{- end -}}
{{- if $us.enabled -}}
{{- if not (kindIs "slice" $us.keys) -}}
{{- fail "orchestrator.userSecrets.keys must be a list of { id, property }" -}}
{{- end -}}
{{- if not $us.keys -}}
{{- fail "orchestrator.userSecrets.keys must list at least one key: with none the orchestrator cannot seal a secret" -}}
{{- end -}}
{{- if gt (len $us.keys) 16 -}}
{{- fail "orchestrator.userSecrets.keys lists more than 16 keys: remove the ones whose secrets have been re-sealed (README.md, \"The key of the stored secrets\")" -}}
{{- end -}}
{{- $ids := list -}}
{{- $properties := list -}}
{{- range $i, $k := $us.keys -}}
{{- $id := toString (get $k "id") -}}
{{- if not (regexMatch "^[A-Za-z0-9._-]{1,64}$" $id) -}}
{{- fail (printf "orchestrator.userSecrets.keys[%d].id must be 1 to 64 characters of A-Z a-z 0-9 . _ -, got %q" $i $id) -}}
{{- end -}}
{{- if has $id $ids -}}
{{- fail (printf "orchestrator.userSecrets.keys[%d].id %q is used twice" $i $id) -}}
{{- end -}}
{{- $ids = append $ids $id -}}
{{- if and $.Values.externalSecrets.enabled (not (get $k "property")) -}}
{{- fail (printf "orchestrator.userSecrets.keys[%d].property must name the property of the AWS secret that holds the key %q (openssl rand -hex 32)" $i $id) -}}
{{- end -}}
{{- if get $k "property" -}}
{{- if has (toString (get $k "property")) $properties -}}
{{- fail (printf "orchestrator.userSecrets.keys[%d].property %q is read by another key: two ids for one key rotate nothing" $i (get $k "property")) -}}
{{- end -}}
{{- $properties = append $properties (toString (get $k "property")) -}}
{{- end -}}
{{- end -}}
{{- if not (has (toString $us.current) $ids) -}}
{{- fail (printf "orchestrator.userSecrets.current %q is not the id of one of orchestrator.userSecrets.keys (%s)" (toString $us.current) (join ", " $ids)) -}}
{{- end -}}
{{- end -}}
{{- /* Surfaces: the edge routes agui and the resource API; thread-tools is in-cluster; mcp is routed by an edge that is not this chart's. */ -}}
{{- range .Values.orchestrator.surfaces -}}
{{- if not (has . (list "agui" "thread-tools" "mcp")) -}}
{{- fail (printf "orchestrator.surfaces: %q is not served by this chart: the webhooks need keys and routes of the edge it does not have yet (ADR 0041)" .) -}}
{{- end -}}
{{- end -}}
{{- $hosts := .Values.orchestrator.mcp.allowedHosts -}}
{{- if and (has "mcp" .Values.orchestrator.surfaces) (not (and (kindIs "slice" $hosts) $hosts)) -}}
{{- fail "orchestrator.mcp.allowedHosts is required with the surface mcp: the host names a client calls it by" -}}
{{- end -}}
{{- if and $hosts (not (has "mcp" .Values.orchestrator.surfaces)) -}}
{{- fail "orchestrator.mcp.allowedHosts is set without mcp in orchestrator.surfaces: it would be ignored" -}}
{{- end -}}
{{- if not (has "agui" .Values.orchestrator.surfaces) -}}
{{- fail "orchestrator.surfaces must include agui: it is what the web speaks" -}}
{{- end -}}
{{- /* The wait of a hand-off (ADR 0074): a whole number of seconds the orchestrator would refuse at startup (exit 78) if it were out of range. */ -}}
{{- $expiry := .Values.orchestrator.teams.approvalExpiry -}}
{{- if not (kindIs "invalid" $expiry) -}}
{{- if or (not (or (kindIs "float64" $expiry) (kindIs "int64" $expiry) (kindIs "int" $expiry))) (lt (float64 $expiry) 60.0) (gt (float64 $expiry) 86400.0) (ne (float64 (int64 $expiry)) (float64 $expiry)) -}}
{{- fail (printf "orchestrator.teams.approvalExpiry is a whole number of seconds from 60 to 86400, or null (the orchestrator's default), got %v" $expiry) -}}
{{- end -}}
{{- end -}}
{{- /* The history read (ADR 0059): a switch, and counts the orchestrator would refuse at startup (exit 78) if they were out of range. */ -}}
{{- $history := .Values.orchestrator.history -}}
{{- if not (kindIs "bool" $history.windowed) -}}
{{- fail (printf "orchestrator.history.windowed must be true or false, got %v" $history.windowed) -}}
{{- end -}}
{{- range $key, $range := dict "initialTurns" (list 1 100) "pageTurns" (list 1 100) "maxTurns" (list 1 1000) "maxPageBytes" (list 65536 67108864) -}}
{{- /* `index`, not `get`: a key Helm dropped (a null in the values, which some Helm versions drop from the defaults too) is nil, where `get` says "" */ -}}
{{- $value := index $history $key -}}
{{- if not (kindIs "invalid" $value) -}}
{{- if or (not (or (kindIs "float64" $value) (kindIs "int64" $value) (kindIs "int" $value))) (lt (float64 $value) (float64 (index $range 0))) (gt (float64 $value) (float64 (index $range 1))) (ne (float64 (int64 $value)) (float64 $value)) -}}
{{- fail (printf "orchestrator.history.%s is an integer from %v to %v, or null (the orchestrator's default)" $key (index $range 0) (index $range 1)) -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- /* The orchestrator's pool and statement bound (docs/api/config.md, "The pool"): whole numbers in the ranges the orchestrator itself enforces at start (exit 78), or null. */ -}}
{{- $odb := .Values.orchestrator.database | default dict -}}
{{- $opool := $odb.pool | default dict -}}
{{- range $key, $range := dict "maxConnections" (list 2 1000) "minConnections" (list 0 1000) "acquireTimeoutMs" (list 1 3600000) "idleTimeoutMs" (list 0 86400000) "maxLifetimeMs" (list 0 604800000) -}}
{{- $value := index $opool $key -}}
{{- if not (kindIs "invalid" $value) -}}
{{- if or (not (or (kindIs "float64" $value) (kindIs "int64" $value) (kindIs "int" $value))) (lt (float64 $value) (float64 (index $range 0))) (gt (float64 $value) (float64 (index $range 1))) (ne (float64 (int64 $value)) (float64 $value)) -}}
{{- fail (printf "orchestrator.database.pool.%s is a whole number from %v to %v, or null (the orchestrator's default)" $key (index $range 0) (index $range 1)) -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- $stmt := index $odb "statementTimeoutMs" -}}
{{- if not (kindIs "invalid" $stmt) -}}
{{- if or (not (or (kindIs "float64" $stmt) (kindIs "int64" $stmt) (kindIs "int" $stmt))) (lt (float64 $stmt) 0.0) (gt (float64 $stmt) 3600000.0) (ne (float64 (int64 $stmt)) (float64 $stmt)) -}}
{{- fail (printf "orchestrator.database.statementTimeoutMs is a whole number from 0 to 3600000, or null (the orchestrator's default), got %v" $stmt) -}}
{{- end -}}
{{- end -}}
{{- if not (kindIs "invalid" (index $opool "minConnections")) -}}
{{- $poolMax := 10.0 -}}
{{- if not (kindIs "invalid" (index $opool "maxConnections")) -}}{{- $poolMax = float64 (index $opool "maxConnections") -}}{{- end -}}
{{- if gt (float64 (index $opool "minConnections")) $poolMax -}}
{{- fail (printf "orchestrator.database.pool.minConnections (%v) must be at most the pool size, orchestrator.database.pool.maxConnections (%v; 10 when null)" (index $opool "minConnections") $poolMax) -}}
{{- end -}}
{{- end -}}
{{- $largest := 100.0 -}}
{{- if not (kindIs "invalid" $history.maxTurns) -}}
{{- $largest = float64 $history.maxTurns -}}
{{- end -}}
{{- range $key := list "initialTurns" "pageTurns" -}}
{{- $value := index $history $key -}}
{{- if and (not (kindIs "invalid" $value)) (gt (float64 $value) $largest) -}}
{{- fail (printf "orchestrator.history.%s is above orchestrator.history.maxTurns (default 100): the server would refuse the page the web asks for" $key) -}}
{{- end -}}
{{- end -}}
{{- /* The interface languages the deployment offers (ADR 0085, card ANR-957): each a BCP 47 tag, at most 32, none twice
       (case-insensitively). Empty is the orchestrator's own default, so nothing is written then. */ -}}
{{- $languages := .Values.orchestrator.languages -}}
{{- if not (kindIs "slice" $languages) -}}
{{- fail (printf "orchestrator.languages must be a list of BCP 47 tags, got %s" (kindOf $languages)) -}}
{{- end -}}
{{- if gt (len $languages) 32 -}}
{{- fail (printf "orchestrator.languages has %d entries: at most 32" (len $languages)) -}}
{{- end -}}
{{- $seen := list -}}
{{- range $language := $languages -}}
{{- if not (kindIs "string" $language) -}}
{{- fail (printf "orchestrator.languages entries must be strings, got %s" (kindOf $language)) -}}
{{- end -}}
{{- if or (gt (len $language) 35) (not (regexMatch "^[A-Za-z]{2,8}(-[A-Za-z]{4})?(-([A-Za-z]{2}|[0-9]{3}))?$" $language)) -}}
{{- fail (printf "orchestrator.languages entry %q is not a language tag an interface offers (a language, an optional script of 4 letters and an optional region of 2 letters or 3 digits, at most 35 bytes)" $language) -}}
{{- end -}}
{{- $folded := lower $language -}}
{{- if has $folded $seen -}}
{{- fail (printf "orchestrator.languages names %q twice (subtags are case-insensitive)" $language) -}}
{{- end -}}
{{- $seen = append $seen $folded -}}
{{- end -}}
{{- /* The model. */ -}}
{{- if and .Values.model.baseUrl (not (regexMatch "^https?://[^/]" (toString .Values.model.baseUrl))) -}}
{{- fail "model.baseUrl must be an http(s) URL" -}}
{{- end -}}
{{- /* The address from the AWS secret: a real boolean (`--set model.baseUrlFromSecret=false` is one; the string "false" would be on), never beside a written address, and with the name of its property. */ -}}
{{- if not (kindIs "bool" .Values.model.baseUrlFromSecret) -}}
{{- fail (printf "model.baseUrlFromSecret must be true or false, got %v" .Values.model.baseUrlFromSecret) -}}
{{- end -}}
{{- if and .Values.model.baseUrlFromSecret .Values.model.baseUrl -}}
{{- fail "model.baseUrl and model.baseUrlFromSecret are both set: the address is written in the values or kept in the AWS secret, not both" -}}
{{- end -}}
{{- /* The property is only read by the ExternalSecrets: with `externalSecrets.enabled: false` the Secrets are the deployment's own. */ -}}
{{- if and .Values.model.baseUrlFromSecret .Values.externalSecrets.enabled (not .Values.externalSecrets.properties.modelBaseUrl) -}}
{{- fail "model.baseUrlFromSecret needs externalSecrets.properties.modelBaseUrl: the property of the AWS secret that holds the address (model_base_url)" -}}
{{- end -}}
{{- /* The orchestrator's own service account and signing leaf (ADR 0126). The provisioner's service account moved to
       `orchestrator.serviceAccount`: a value left under the old key would be silently ignored, so it is refused. */ -}}
{{- if hasKey .Values.orchestrator.provisioner "serviceAccount" -}}
{{- fail "orchestrator.provisioner.serviceAccount moved to orchestrator.serviceAccount (ADR 0126): the orchestrator's pods run as one service account of their own, whatever is on" -}}
{{- end -}}
{{- $sa := .Values.orchestrator.serviceAccount -}}
{{- if not (kindIs "map" $sa) -}}
{{- fail "orchestrator.serviceAccount must be a map of create, name and annotations" -}}
{{- end -}}
{{- if not (and (kindIs "string" $sa.name) (regexMatch "^[a-z0-9]([-a-z0-9.]{0,251}[a-z0-9])?$" $sa.name)) -}}
{{- fail (printf "orchestrator.serviceAccount.name must be a DNS-1123 name (lower-case letters, digits, '-' and '.'), got %q" (toString $sa.name)) -}}
{{- end -}}
{{- if not (kindIs "bool" $sa.create) -}}
{{- fail "orchestrator.serviceAccount.create must be true or false" -}}
{{- end -}}
{{- $leaf := .Values.orchestrator.leaf -}}
{{- if not (and (kindIs "map" $leaf) (kindIs "bool" $leaf.enabled)) -}}
{{- fail "orchestrator.leaf must be a map, and orchestrator.leaf.enabled true or false" -}}
{{- end -}}
{{- if $leaf.enabled -}}
{{- if not (regexMatch "^https?://[^/@?#\\s]+(/[^?#\\s]*)?$" (toString $leaf.issuerUrl)) -}}
{{- fail (printf "orchestrator.leaf.issuerUrl must be the identity provider's in-cluster http(s) address when orchestrator.leaf.enabled is true, got %q" (toString $leaf.issuerUrl)) -}}
{{- end -}}
{{- if not (and (kindIs "string" $leaf.audience) (regexMatch "^[^\\s]{1,253}$" $leaf.audience)) -}}
{{- fail (printf "orchestrator.leaf.audience must be one word of 1 to 253 characters (the identity provider's name, the audience of the projected token), got %q" (toString $leaf.audience)) -}}
{{- end -}}
{{- end -}}
{{- /* The orchestrator's own model calls (ADR 0123, ADR 0126): the model gateway itself, each call signed in process with the
       orchestrator's own leaf. A signing proxy for them is refused (a sidecar signer is on the pod's own address), and so are tasks
       with no leaf to sign with: they would send nothing. */ -}}
{{- if and .Values.orchestrator.tasks.baseUrl (not (regexMatch "^https?://[^/]" (toString .Values.orchestrator.tasks.baseUrl))) -}}
{{- fail "orchestrator.tasks.baseUrl must be an http(s) URL" -}}
{{- end -}}
{{- if regexMatch "(?i)^https?://(localhost|127\\.[0-9.]+|\\[::1\\]|0\\.0\\.0\\.0)([:/]|$)" (toString .Values.orchestrator.tasks.baseUrl) -}}
{{- fail "orchestrator.tasks.baseUrl is a loopback address: that is a signing proxy beside the pod, which utility calls no longer use (ADR 0126). Point it at the model gateway: the orchestrator signs each call itself with its own leaf (orchestrator.leaf)" -}}
{{- end -}}
{{- if and (or .Values.orchestrator.tasks.title.model .Values.orchestrator.tasks.description.model) (not .Values.orchestrator.tasks.baseUrl) -}}
{{- fail "orchestrator.tasks.title.model or description.model is set but orchestrator.tasks.baseUrl is empty: a task needs an endpoint, the model gateway" -}}
{{- end -}}
{{- if and .Values.orchestrator.tasks.reasoningEffort (not (has (toString .Values.orchestrator.tasks.reasoningEffort) (list "none" "minimal" "low" "medium" "high" "xhigh" "max"))) -}}
{{- fail (printf "orchestrator.tasks.reasoningEffort must be empty or one of none, minimal, low, medium, high, xhigh, max, got %q" (toString .Values.orchestrator.tasks.reasoningEffort)) -}}
{{- end -}}
{{- if and .Values.orchestrator.tasks.reasoningEffort (not .Values.orchestrator.tasks.baseUrl) -}}
{{- fail "orchestrator.tasks.reasoningEffort is set but orchestrator.tasks.baseUrl is empty: it is a setting of the tasks' endpoint" -}}
{{- end -}}
{{- if and .Values.orchestrator.tasks.baseUrl (not $leaf.enabled) -}}
{{- fail "orchestrator.tasks.baseUrl is set but orchestrator.leaf.enabled is false: the orchestrator signs each utility call with its own leaf (ADR 0126), and a signing proxy is no longer an option" -}}
{{- end -}}
{{- if .Values.chat.enabled -}}
{{- if not (include "agentic.hasModel" .) -}}
{{- fail "chat.enabled needs model.baseUrl (or model.baseUrlFromSecret): the chat agent talks to a model" -}}
{{- end -}}
{{- if not .Values.chat.model -}}
{{- fail "chat.enabled needs chat.model: the model's name at model.baseUrl" -}}
{{- end -}}
{{- end -}}
{{- $window := .Values.chat.contextWindow -}}
{{- if not (kindIs "invalid" $window) -}}
{{- if not (or (kindIs "float64" $window) (kindIs "int64" $window) (kindIs "int" $window)) -}}
{{- fail "chat.contextWindow is a number of tokens (an integer from 1 to 9007199254740991), or null" -}}
{{- end -}}
{{- if or (lt (float64 $window) 1.0) (gt (float64 $window) 9007199254740991.0) (ne (float64 (int64 $window)) (float64 $window)) -}}
{{- fail "chat.contextWindow is a number of tokens (an integer from 1 to 9007199254740991), or null" -}}
{{- end -}}
{{- end -}}
{{- /* The agents. */ -}}
{{- if not .Values.agents -}}
{{- fail "agents must list at least one agent" -}}
{{- end -}}
{{- $ids := dict -}}
{{- range $i, $a := .Values.agents -}}
{{- if not $a.id -}}{{- fail (printf "agents[%d].id is required" $i) -}}{{- end -}}
{{- if not $a.name -}}{{- fail (printf "agents[%d] (%s): name is required" $i $a.id) -}}{{- end -}}
{{- if hasKey $ids $a.id -}}{{- fail (printf "agents: the id %q is listed twice" $a.id) -}}{{- end -}}
{{- $_ := set $ids $a.id true -}}
{{- if not (tpl (toString ($a.cardUrl | default "")) $) -}}{{- fail (printf "agents[%d] (%s): cardUrl is required" $i $a.id) -}}{{- end -}}
{{- /* The wire of each agent (ADR 0126): `compact` (the default) needs the orchestrator's leaf and takes no bearer. */ -}}
{{- $wire := toString ($a.wire | default "compact") -}}
{{- if not (has $wire (list "compact" "a2a")) -}}{{- fail (printf "agents[%d] (%s): wire must be compact or a2a, got %q" $i $a.id $wire) -}}{{- end -}}
{{- if and (eq $wire "compact") $a.tokenEnv -}}{{- fail (printf "agents[%d] (%s): tokenEnv applies to wire: a2a only: a compact agent is called with the orchestrator's own signature and takes no bearer" $i $a.id) -}}{{- end -}}
{{- if and (eq $wire "compact") (not $.Values.orchestrator.leaf.enabled) -}}{{- fail (printf "agents[%d] (%s): wire compact needs orchestrator.leaf.enabled: the orchestrator signs each call with its own leaf (set wire: a2a for an agent that is not ours)" $i $a.id) -}}{{- end -}}
{{- if $a.tokenEnv -}}
{{- if not (hasKey $.Values.externalSecrets.agentTokens $a.tokenEnv) -}}
{{- fail (printf "agents[%d] (%s): tokenEnv %s has no property in externalSecrets.agentTokens" $i $a.id $a.tokenEnv) -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- /* Aliases (ADR 0049): other names of an agent. Not an id, not another agent's alias, as the orchestrator refuses at startup. */ -}}
{{- $names := deepCopy $ids -}}
{{- range $i, $a := .Values.agents -}}
{{- range $alias := ($a.aliases | default list) -}}
{{- if eq (toString $alias) $a.id -}}{{- fail (printf "agents[%d] (%s): the alias %q is the agent's own id" $i $a.id (toString $alias)) -}}{{- end -}}
{{- if hasKey $names (toString $alias) -}}{{- fail (printf "agents[%d] (%s): the alias %q is already an id or an alias of another agent" $i $a.id (toString $alias)) -}}{{- end -}}
{{- $_ := set $names (toString $alias) true -}}
{{- end -}}
{{- end -}}
{{- if and .Values.chat.enabled (not (hasKey $ids "chat")) -}}
{{- fail "chat.enabled is true but agents lists no agent with the id chat: the orchestrator would never call it" -}}
{{- end -}}
{{- if and .Values.chat.enabled (not (hasKey .Values.externalSecrets.agentTokens .Values.chat.tokenEnv)) -}}
{{- fail (printf "chat.tokenEnv %s has no property in externalSecrets.agentTokens" .Values.chat.tokenEnv) -}}
{{- end -}}
{{- /* The browser agent (ADR 0057). */ -}}
{{- if not (kindIs "bool" .Values.browser.enabled) -}}
{{- fail (printf "browser.enabled must be true or false, got %v" .Values.browser.enabled) -}}
{{- end -}}
{{- if not (kindIs "bool" .Values.browser.chatSubagent) -}}
{{- fail (printf "browser.chatSubagent must be true or false, got %v" .Values.browser.chatSubagent) -}}
{{- end -}}
{{- /* The chat's remote sub-agent (ADR 0057, amended 2026-10-09): the browser's Service, the chat that calls it and the bearer the call
       carries, or nothing. Without one of them the chat would call no Service, nobody would call, or the chat would stop at startup
       (adam-agent refuses an `auth: bearer:VAR` whose variable is empty, exit 78). */ -}}
{{- if .Values.browser.chatSubagent -}}
{{- if not .Values.browser.enabled -}}
{{- fail "browser.chatSubagent needs browser.enabled: the chat's sub-agent `browser` calls the browser agent's Service" -}}
{{- end -}}
{{- if not .Values.chat.enabled -}}
{{- fail "browser.chatSubagent needs chat.enabled: it is a sub-agent of the chat agent" -}}
{{- end -}}
{{- if not (get .Values.externalSecrets.agentTokens (toString .Values.browser.tokenEnv)) -}}
{{- fail (printf "browser.chatSubagent needs the browser's bearer: externalSecrets.agentTokens.%s names the AWS property the chat sends it from" (toString .Values.browser.tokenEnv)) -}}
{{- end -}}
{{- end -}}
{{- if .Values.browser.enabled -}}
{{- if not (include "agentic.hasModel" .) -}}
{{- fail "browser.enabled needs model.baseUrl (or model.baseUrlFromSecret): the browser agent talks to a model" -}}
{{- end -}}
{{- if not (.Values.browser.model | default .Values.chat.model) -}}
{{- fail "browser.enabled needs browser.model (or chat.model): the model's name at model.baseUrl" -}}
{{- end -}}
{{- if ne (toString .Values.browser.replicas) "1" -}}
{{- fail (printf "browser.replicas must be 1, got %v: one browser per task, and adam-agent at the pinned revision moves a run between workers at every step, so a second replica would open another pod's browser in the middle of a task (ADR 0057)" .Values.browser.replicas) -}}
{{- end -}}
{{- if not (hasKey .Values.externalSecrets.agentTokens .Values.browser.tokenEnv) -}}
{{- fail (printf "browser.tokenEnv %s has no property in externalSecrets.agentTokens" .Values.browser.tokenEnv) -}}
{{- end -}}
{{- $p := .Values.browser.obscura.port -}}
{{- if or (not (or (kindIs "float64" $p) (kindIs "int64" $p) (kindIs "int" $p))) (lt (float64 $p) 1.0) (gt (float64 $p) 65535.0) (eq (int $p) 8080) -}}
{{- fail "browser.obscura.port is the loopback port of the browser's MCP server: a number from 1 to 65535, not 8080 (the agent's)" -}}
{{- end -}}
{{- $window := .Values.browser.contextWindow -}}
{{- if not (kindIs "invalid" $window) -}}
{{- if or (not (or (kindIs "float64" $window) (kindIs "int64" $window) (kindIs "int" $window))) (lt (float64 $window) 1.0) (gt (float64 $window) 9007199254740991.0) (ne (float64 (int64 $window)) (float64 $window)) -}}
{{- fail "browser.contextWindow is a number of tokens (an integer from 1 to 9007199254740991), or null" -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- /* The artifact store (ADR 0032): a directory on a volume, or an S3 bucket (AWS, another server, or the RustFS of this release). */ -}}
{{- if not (has (toString .Values.orchestrator.artifacts.store) (list "fs" "s3")) -}}
{{- fail (printf "orchestrator.artifacts.store must be fs or s3, got %q" (toString .Values.orchestrator.artifacts.store)) -}}
{{- end -}}
{{- /* Several orchestrator processes (role `all` each): claims are rows with leases, the wakeups are LISTEN/NOTIFY every process hears, the migrations take an advisory lock,
       and any process serves any stream, so the log needs nothing of the pod (docs/architecture.md, ADR 0001, ADR 0015). What is per process is refused or named in the README. */ -}}
{{- $reps := .Values.orchestrator.replicas -}}
{{- if or (not (or (kindIs "float64" $reps) (kindIs "int64" $reps) (kindIs "int" $reps))) (lt (float64 $reps) 1.0) (gt (float64 $reps) 10.0) (ne (float64 (int64 $reps)) (float64 $reps)) -}}
{{- fail (printf "orchestrator.replicas must be a whole number from 1 to 10, got %v" $reps) -}}
{{- end -}}
{{- if gt (int $reps) 1 -}}
{{- if ne (toString .Values.orchestrator.artifacts.store) "s3" -}}
{{- fail (printf "orchestrator.replicas %v needs orchestrator.artifacts.store: s3: the directory store is one ReadWriteOnce volume that a second pod cannot mount, and two writers on it are not a store (ADR 0032)" $reps) -}}
{{- end -}}
{{- if include "agentic.orchestratorDpop" . -}}
{{- fail (printf "orchestrator.replicas %v needs auth.browser.enabled: false (or web.apiOrigin, where an external edge verifies the proofs): the orchestrator remembers the jti of a DPoP proof in the memory of its process, so several processes would accept a replayed proof once each (docs/api/config.md, DPoP)" $reps) -}}
{{- end -}}
{{- end -}}
{{- if not (kindIs "bool" .Values.rustfs.enabled) -}}
{{- fail (printf "rustfs.enabled must be true or false, got %v" .Values.rustfs.enabled) -}}
{{- end -}}
{{- /* The Job that moves the directory store's files into the bucket (ADR 0058, A5.4). Its flags first: the rules below read them. */ -}}
{{- $mig := .Values.orchestrator.artifacts.migrate -}}
{{- if not (kindIs "bool" $mig.enabled) -}}
{{- fail (printf "orchestrator.artifacts.migrate.enabled must be true or false, got %v" $mig.enabled) -}}
{{- end -}}
{{- if not (kindIs "bool" $mig.dryRun) -}}
{{- fail (printf "orchestrator.artifacts.migrate.dryRun must be true or false, got %v" $mig.dryRun) -}}
{{- end -}}
{{- if not (kindIs "bool" $mig.allowEmpty) -}}
{{- fail (printf "orchestrator.artifacts.migrate.allowEmpty must be true or false, got %v" $mig.allowEmpty) -}}
{{- end -}}
{{- if and $mig.enabled (not (include "agentic.artifactsS3" .)) (not .Values.rustfs.enabled) (not .Values.orchestrator.artifacts.s3.bucket) -}}
{{- fail "orchestrator.artifacts.migrate.enabled needs a bucket to copy into: orchestrator.artifacts.store: s3, or (while the store is still fs, which is the order of the steps) the S3 target: orchestrator.artifacts.s3.bucket with its endpoint and region and the AWS properties, or rustfs.enabled" -}}
{{- end -}}
{{- if and .Values.rustfs.enabled (not (include "agentic.artifactsS3" .)) (not $mig.enabled) -}}
{{- fail "rustfs.enabled is the store of orchestrator.artifacts.store s3 (or, while the store is still fs, the bucket the migration Job copies into, orchestrator.artifacts.migrate.enabled): otherwise nothing would use it" -}}
{{- end -}}
{{- /* The S3 settings are checked when the orchestrator uses them, and when only the migration Job does (the order of the steps: copy, then switch). */ -}}
{{- if or (include "agentic.artifactsS3" .) $mig.enabled -}}
{{- $s3 := .Values.orchestrator.artifacts.s3 -}}
{{- $bucket := include "agentic.artifactsS3.bucket" . -}}
{{- if not (regexMatch "^[a-z0-9][a-z0-9.-]{1,61}[a-z0-9]$" $bucket) -}}
{{- fail (printf "orchestrator.artifacts.s3.bucket must be a bucket name (3 to 63 of a-z, 0-9, - and ., a letter or a digit at both ends), got %q; with rustfs.enabled it may be empty (rustfs.bucket)" $bucket) -}}
{{- end -}}
{{- /* Without an endpoint the store addresses AWS S3 in virtual-hosted style (`<bucket>.s3.<region>.amazonaws.com`), where a dot in the
       name breaks the certificate's match; with an endpoint (another server, or RustFS) it is path style. */ -}}
{{- if and (contains "." $bucket) (not (include "agentic.artifactsS3.endpoint" .)) -}}
{{- fail (printf "orchestrator.artifacts.s3.bucket %q has a dot: without an endpoint the store reaches AWS S3 in virtual-hosted style, where a dotted name breaks TLS; name the bucket without dots, or set orchestrator.artifacts.s3.endpoint" $bucket) -}}
{{- end -}}
{{- if and .Values.rustfs.enabled $s3.endpoint -}}
{{- fail "orchestrator.artifacts.s3.endpoint must be empty with rustfs.enabled: the endpoint is the RustFS Service of this release" -}}
{{- end -}}
{{- if and $s3.endpoint (not (regexMatch "^https?://[^/@?#]+(/[^@?#]*)?$" (toString $s3.endpoint))) -}}
{{- fail "orchestrator.artifacts.s3.endpoint must be an http(s) URL with a host and no credentials, query or fragment" -}}
{{- end -}}
{{- if and $s3.prefix (or (not (regexMatch "^[A-Za-z0-9._/-]{1,128}$" (toString $s3.prefix))) (contains ".." (toString $s3.prefix))) -}}
{{- fail "orchestrator.artifacts.s3.prefix is at most 128 of A-Z, a-z, 0-9, ., _, - and /, with no .." -}}
{{- end -}}
{{- if not (regexMatch "^[a-z0-9-]+$" (toString $s3.region)) -}}
{{- fail "orchestrator.artifacts.s3.region must be a region name (us-east-1)" -}}
{{- end -}}
{{- $t := $s3.timeoutSecs -}}
{{- if or (not (or (kindIs "float64" $t) (kindIs "int64" $t) (kindIs "int" $t))) (lt (float64 $t) 1.0) (gt (float64 $t) 3600.0) -}}
{{- fail "orchestrator.artifacts.s3.timeoutSecs is a number of seconds from 1 to 3600" -}}
{{- end -}}
{{- end -}}
{{- /* Large files and the public files host (ADR 0058). What the orchestrator refuses at startup (exit 78: orch-config's rules.rs, `uploads`
       and `downloads`) is refused here instead, with the key. A setting of something that is off (an `upload` that is not `enabled`) is not read. */ -}}
{{- $art := .Values.orchestrator.artifacts -}}
{{- $s3on := include "agentic.artifactsS3" . -}}
{{- if not (kindIs "bool" .Values.rustfs.ingress.enabled) -}}
{{- fail (printf "rustfs.ingress.enabled must be true or false, got %v" .Values.rustfs.ingress.enabled) -}}
{{- end -}}
{{- if not (kindIs "bool" $art.upload.enabled) -}}
{{- fail (printf "orchestrator.artifacts.upload.enabled must be true or false, got %v" $art.upload.enabled) -}}
{{- end -}}
{{- if .Values.rustfs.ingress.enabled -}}
{{- $fh := .Values.rustfs.ingress -}}
{{- if not .Values.rustfs.enabled -}}
{{- fail "rustfs.ingress.enabled puts the public files host in front of the RustFS of this release: it needs rustfs.enabled" -}}
{{- end -}}
{{- if not $fh.host -}}
{{- fail "rustfs.ingress.host is required with rustfs.ingress.enabled: the public files host, a DNS name with no scheme (the deployment's own value, for example agentic-files.servers.segning.pro)" -}}
{{- end -}}
{{- if not (regexMatch "^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$" (toString $fh.host)) -}}
{{- fail (printf "rustfs.ingress.host must be a lower-case DNS name with no scheme, port or path, got %q" (toString $fh.host)) -}}
{{- end -}}
{{- if gt (len (toString $fh.host)) 253 -}}
{{- fail (printf "rustfs.ingress.host is %d characters, at most 253 (a DNS name)" (len (toString $fh.host))) -}}
{{- end -}}
{{- range (splitList "." (toString $fh.host)) -}}
{{- if gt (len .) 63 -}}
{{- fail (printf "rustfs.ingress.host: the label %q is %d characters, at most 63 (a DNS label)" . (len .)) -}}
{{- end -}}
{{- end -}}
{{- if eq (toString $fh.host) (toString .Values.host) -}}
{{- fail "rustfs.ingress.host must not be the app's host: the files host routes the bucket and nothing else, the app's host the app" -}}
{{- end -}}
{{- if and .Values.networkPolicy.enabled (not .Values.networkPolicy.ingressControllerNamespace) -}}
{{- fail "rustfs.ingress.enabled with networkPolicy.enabled needs networkPolicy.ingressControllerNamespace, the namespace of the ingress controller (Traefik): without it the proxy admits any source on its port, and the proxy trusts the forwarding headers of the private ranges, so any pod could send them. (networkPolicy.enabled=false is the other way, and is the cluster's to guarantee.)" -}}
{{- end -}}
{{- if not (or $fh.clusterIssuer .Values.ingress.clusterIssuer) -}}
{{- fail "rustfs.ingress.enabled needs a cert-manager ClusterIssuer: rustfs.ingress.clusterIssuer, or ingress.clusterIssuer" -}}
{{- end -}}
{{- include "agentic.checkOrigins" (dict "name" "rustfs.ingress.corsOrigins" "origins" $fh.corsOrigins) -}}
{{- include "agentic.checkWhole" (dict "name" "rustfs.ingress.proxy.replicas" "value" $fh.proxy.replicas "min" 1 "max" 10) -}}
{{- end -}}
{{- /* The public endpoint: the host of every presigned URL. */ -}}
{{- $public := include "agentic.artifactsS3.publicEndpoint" . -}}
{{- if not (kindIs "string" $art.s3.publicEndpoint) -}}
{{- fail "orchestrator.artifacts.s3.publicEndpoint must be a string: an https URL, or empty" -}}
{{- end -}}
{{- if $art.s3.publicEndpoint -}}
{{- if not $s3on -}}
{{- fail "orchestrator.artifacts.s3.publicEndpoint needs orchestrator.artifacts.store: s3: the directory store presigns nothing" -}}
{{- end -}}
{{- if hasPrefix "http://" (lower $public) -}}
{{- fail "orchestrator.artifacts.s3.publicEndpoint must be https: the orchestrator runs in production, and a presigned URL is a credential for its minutes and the files travel on it (an http one is exit 78)" -}}
{{- end -}}
{{- if not (regexMatch "^https://[^/@?#[:space:]]+(/[^@?#[:space:]]*)?$" $public) -}}
{{- fail "orchestrator.artifacts.s3.publicEndpoint must be an https URL with a host and no credentials, query or fragment" -}}
{{- end -}}
{{- if and .Values.rustfs.ingress.enabled (ne $public (printf "https://%s" (include "agentic.filesHost.name" .))) -}}
{{- fail (printf "orchestrator.artifacts.s3.publicEndpoint is %q, and the files host is https://%s: leave it empty (it is then the files host), or name exactly that URL; the proxy routes only the bucket's path, and SigV4 signs the host" $public (include "agentic.filesHost.name" .)) -}}
{{- end -}}
{{- end -}}
{{- /* Downloads. */ -}}
{{- if not (has (toString $art.s3.downloads) (list "stream" "redirect")) -}}
{{- fail (printf "orchestrator.artifacts.s3.downloads must be stream or redirect, got %q" (toString $art.s3.downloads)) -}}
{{- end -}}
{{- if eq (toString $art.s3.downloads) "redirect" -}}
{{- if not $s3on -}}
{{- fail "orchestrator.artifacts.s3.downloads: redirect needs orchestrator.artifacts.store: s3: the directory store cannot presign a URL" -}}
{{- end -}}
{{- if not $public -}}
{{- fail "orchestrator.artifacts.s3.downloads: redirect needs a public endpoint, the host the browser is sent to: rustfs.ingress.enabled (the files host), or orchestrator.artifacts.s3.publicEndpoint" -}}
{{- end -}}
{{- end -}}
{{- if not (kindIs "invalid" $art.s3.presignTtlSecs) -}}
{{- if not $s3on -}}
{{- fail "orchestrator.artifacts.s3.presignTtlSecs needs orchestrator.artifacts.store: s3" -}}
{{- end -}}
{{- include "agentic.checkWhole" (dict "name" "orchestrator.artifacts.s3.presignTtlSecs" "value" $art.s3.presignTtlSecs "min" 30 "max" 3600) -}}
{{- end -}}
{{- /* Uploads. */ -}}
{{- $perJob := int64 104857600 -}}
{{- if not (kindIs "invalid" $art.maxPerJobBytes) -}}
{{- include "agentic.checkWhole" (dict "name" "orchestrator.artifacts.maxPerJobBytes" "value" $art.maxPerJobBytes "min" 1 "max" 4294967296) -}}
{{- $perJob = int64 $art.maxPerJobBytes -}}
{{- end -}}
{{- if $art.upload.enabled -}}
{{- if not $s3on -}}
{{- fail "orchestrator.artifacts.upload.enabled needs orchestrator.artifacts.store: s3: the directory store cannot presign a URL" -}}
{{- end -}}
{{- if not $public -}}
{{- fail "orchestrator.artifacts.upload.enabled needs a public endpoint, the host of the presigned URLs an agent reaches the bucket at: rustfs.ingress.enabled (the files host), or orchestrator.artifacts.s3.publicEndpoint" -}}
{{- end -}}
{{- if not (has "thread-tools" .Values.orchestrator.surfaces) -}}
{{- fail "orchestrator.artifacts.upload.enabled needs the thread-tools surface in orchestrator.surfaces: request_upload is a tool of its endpoint (ADR 0058)" -}}
{{- end -}}
{{- if kindIs "invalid" $art.upload.maxBytes -}}
{{- fail "orchestrator.artifacts.upload.enabled needs orchestrator.artifacts.upload.maxBytes: the most one uploaded file may be, in bytes" -}}
{{- end -}}
{{- include "agentic.checkWhole" (dict "name" "orchestrator.artifacts.upload.maxBytes" "value" $art.upload.maxBytes "min" 1 "max" 5368709120) -}}
{{- if gt (int64 $art.upload.maxBytes) $perJob -}}
{{- fail (printf "orchestrator.artifacts.upload.maxBytes is more than the most bytes a job keeps (artifacts.maxPerJobBytes, %d): a file larger than a job may keep could never be kept; raise orchestrator.artifacts.maxPerJobBytes (up to 4294967296) or lower maxBytes" $perJob) -}}
{{- end -}}
{{- if not (kindIs "invalid" $art.upload.ttlSecs) -}}
{{- include "agentic.checkWhole" (dict "name" "orchestrator.artifacts.upload.ttlSecs" "value" $art.upload.ttlSecs "min" 30 "max" 3600) -}}
{{- end -}}
{{- end -}}
{{- /* The migration Job's own limits (its flags and its target are checked with the artifact store above). */ -}}
{{- if $mig.enabled -}}
{{- include "agentic.checkWhole" (dict "name" "orchestrator.artifacts.migrate.activeDeadlineSeconds" "value" $mig.activeDeadlineSeconds "min" 60 "max" 86400) -}}
{{- end -}}
{{- /* Secrets. */ -}}
{{- if not .Values.externalSecrets.key -}}
{{- fail "externalSecrets.key is required: the AWS Secrets Manager secret that holds every value" -}}
{{- end -}}
{{- /* oauth2-proxy's session store: a closed set. `redis` needs the password's property (read by oauth2-proxy and by its Redis) and a Redis that
       cannot be told something else by a value. */ -}}
{{- if not (has (toString .Values.oauth2Proxy.sessionStore) (list "cookie" "redis")) -}}
{{- fail (printf "oauth2Proxy.sessionStore must be cookie or redis, got %q" (toString .Values.oauth2Proxy.sessionStore)) -}}
{{- end -}}
{{- if include "agentic.oauth2Redis" . -}}
{{- if and .Values.externalSecrets.enabled (not .Values.externalSecrets.properties.oauth2RedisPassword) -}}
{{- fail "oauth2Proxy.sessionStore redis needs externalSecrets.properties.oauth2RedisPassword: the property of the AWS secret that holds the Redis password (oauth2_redis_password); add it to the AWS secret before turning this on" -}}
{{- end -}}
{{- if not (kindIs "bool" .Values.oauth2Proxy.redis.persistence.enabled) -}}
{{- fail (printf "oauth2Proxy.redis.persistence.enabled must be true or false, got %v" .Values.oauth2Proxy.redis.persistence.enabled) -}}
{{- end -}}
{{- if not (regexMatch "^[1-9][0-9]*(kb|mb|gb)?$" (toString .Values.oauth2Proxy.redis.maxMemory)) -}}
{{- fail (printf "oauth2Proxy.redis.maxMemory must be a number of bytes or one with kb, mb or gb (for example 64mb), got %q" (toString .Values.oauth2Proxy.redis.maxMemory)) -}}
{{- end -}}
{{- end -}}
{{- /* Images: first-party by an explicit commit tag, or by a release version and its digest (the packaged chart of a
       release, ADR 0106: `cargo xtask chart release-pin` sets both); third-party by tag and digest. Never latest, never a moving X.Y. */ -}}
{{- $firstParty := list "orchestrator" "web" -}}
{{- if .Values.webSearch.enabled -}}{{- $firstParty = append $firstParty "webSearch" -}}{{- end -}}
{{- range $c := $firstParty -}}
{{- $img := (get $.Values $c).image -}}
{{- if regexMatch "^[0-9]+\\.[0-9]+\\.[0-9]+$" (toString $img.tag) -}}
{{- if not (regexMatch "^sha256:[0-9a-f]{64}$" (toString $img.digest)) -}}
{{- fail (printf "%s.image.tag %q is a release version, which needs %s.image.digest (sha256:<64 hex digits>): a release is pinned by version and digest" $c (toString $img.tag) $c) -}}
{{- end -}}
{{- else if not (regexMatch "^sha-[0-9a-f]{7}$" (toString $img.tag)) -}}
{{- fail (printf "%s.image.tag must be sha-<7 hex digits> (the commit that built it) or a release version X.Y.Z with its digest, got %q" $c (toString $img.tag)) -}}
{{- end -}}
{{- end -}}
{{- $pinned := list (dict "n" "oauth2Proxy" "i" .Values.oauth2Proxy.image) (dict "n" "edge" "i" .Values.edge.image) -}}
{{- if or .Values.chat.enabled .Values.browser.enabled -}}{{- $pinned = append $pinned (dict "n" "chat" "i" .Values.chat.image) -}}{{- end -}}
{{- if .Values.browser.enabled -}}{{- $pinned = append $pinned (dict "n" "browser.obscura" "i" .Values.browser.obscura.image) -}}{{- end -}}
{{- if .Values.rustfs.enabled -}}{{- $pinned = append $pinned (dict "n" "rustfs" "i" .Values.rustfs.image) -}}{{- end -}}
{{- if include "agentic.oauth2Redis" . -}}{{- $pinned = append $pinned (dict "n" "oauth2Proxy.redis" "i" .Values.oauth2Proxy.redis.image) -}}{{- end -}}
{{- range $p := $pinned -}}
{{- if not (regexMatch "^sha256:[0-9a-f]{64}$" (toString $p.i.digest)) -}}
{{- fail (printf "%s.image.digest must be sha256:<64 hex digits>: a third-party image is pinned by tag and digest" $p.n) -}}
{{- end -}}
{{- if eq (toString $p.i.tag) "latest" -}}{{- fail (printf "%s.image.tag must not be latest" $p.n) -}}{{- end -}}
{{- end -}}
{{- /* Web search and the tool servers. */ -}}
{{- if and .Values.webSearch.enabled (eq (toString .Values.webSearch.image.tag) "sha-0000000") -}}
{{- fail "webSearch.enabled needs webSearch.image.tag to name a built image: sha-0000000 is the placeholder, and the first build of .github/workflows/searxng-mcp.yml on main replaces it" -}}
{{- end -}}
{{- if .Values.webSearch.enabled -}}
{{- if not (has (toString .Values.webSearch.provider) (list "searxng" "brave")) -}}
{{- fail "webSearch.provider must be searxng or brave" -}}
{{- end -}}
{{- if eq (toString .Values.webSearch.provider) "searxng" -}}
{{- if not (regexMatch "^https?://[^/\\s]+" (toString .Values.webSearch.searxngUrl)) -}}
{{- fail "webSearch.provider: searxng needs webSearch.searxngUrl, the address of our SearXNG (http://<service>.<namespace>.svc:8080)" -}}
{{- end -}}
{{- if not .Values.webSearch.searxngTo -}}
{{- fail "webSearch.provider: searxng needs webSearch.searxngTo, the peers the pod's egress may reach on the SearXNG port: its egress to the internet excludes every private range" -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- if and .Values.orchestrator.toolServers.websearch.enabled (not .Values.webSearch.enabled) (not .Values.orchestrator.toolServers.websearch.url) -}}
{{- fail "orchestrator.toolServers.websearch.enabled points at the search pod, which webSearch.enabled=false does not deploy: enable the pod, or give orchestrator.toolServers.websearch.url, the MCP search server to attach instead" -}}
{{- end -}}
{{- if .Values.orchestrator.toolServers.websearch.enabled -}}
{{- with .Values.orchestrator.toolServers.websearch.url -}}
{{- if not (regexMatch "^https?://[^/@?#[:space:]]+(/[^?#[:space:]]*)?$" (toString .)) -}}
{{- fail "orchestrator.toolServers.websearch.url must be an http(s) URL with a host and no user name, password, query or fragment: the token goes in the bearer header, never in the URL" -}}
{{- end -}}
{{- if $.Values.webSearch.enabled -}}
{{- fail "orchestrator.toolServers.websearch.url attaches a search server that is not the pod, and webSearch.enabled deploys the pod: choose one source of search" -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- /* The server of people's documents (`personStamp`, ADR 0138): the orchestrator's rules for it, and no key that would do nothing. */ -}}
{{- $docs := .Values.orchestrator.toolServers.documents -}}
{{- if $docs.enabled -}}
{{- if not (regexMatch "^https?://[^/@?#[:space:]]+(/[^?#[:space:]]*)?$" (toString $docs.url)) -}}
{{- fail "orchestrator.toolServers.documents.url must be an http(s) URL with a host and no user name, password, query or fragment" -}}
{{- end -}}
{{- if not (include "agentic.authEdge" .) -}}
{{- fail "orchestrator.toolServers.documents needs auth.mode edge or jwt_or_edge: the stamp it sends names a person as the edge does" -}}
{{- end -}}
{{- if not (or .Values.orchestrator.projects.documentsEraseUrl (has "documents" (toStrings (default list (default dict .Values.orchestrator.cloudAgents).toolServers)))) -}}
{{- fail "orchestrator.toolServers.documents needs orchestrator.cloudAgents.toolServers to list `documents`, or orchestrator.projects.documentsEraseUrl: only a cloud agent and a project have an address there" -}}
{{- end -}}
{{- range $key := list "agents" "defaultFor" "bearer" -}}
{{- if hasKey $docs $key -}}{{- fail (printf "orchestrator.toolServers.documents.%s: the server takes the person's stamp and belongs to the cloud agents that name it, remove it" $key) -}}{{- end -}}
{{- end -}}
{{- end -}}
{{- /* The server of a person's messages elsewhere (`signing.perAgent`): the orchestrator's rules for it, and its key. */ -}}
{{- $msgs := .Values.orchestrator.toolServers.messages -}}
{{- if $msgs.enabled -}}
{{- if not (regexMatch "^https?://[^/@?#[:space:]]+(/[^?#[:space:]]*)?$" (toString $msgs.url)) -}}
{{- fail "orchestrator.toolServers.messages.url must be an http(s) URL with a host and no user name, password, query or fragment" -}}
{{- end -}}
{{- $audience := $msgs.signing.audience -}}
{{- if or (not (kindIs "string" $audience)) (not $audience) (gt (len (toString $audience)) 256) (regexMatch "[[:cntrl:]]" (toString $audience)) -}}
{{- fail "orchestrator.toolServers.messages.signing.audience is required, a text of 1 to 256 bytes of one line: the name the server calls itself" -}}
{{- end -}}
{{- if not $msgs.signing.keyProperty -}}
{{- fail "orchestrator.toolServers.messages.signing.keyProperty is required: the AWS property of the Ed25519 key that signs its requests" -}}
{{- end -}}
{{- if not (has "messages" (toStrings (default list (default dict .Values.orchestrator.cloudAgents).toolServers))) -}}
{{- fail "orchestrator.toolServers.messages needs orchestrator.cloudAgents.toolServers to list `messages`: only a cloud agent has an address there" -}}
{{- end -}}
{{- range $key := list "agents" "defaultFor" "bearer" -}}
{{- if hasKey $msgs $key -}}{{- fail (printf "orchestrator.toolServers.messages.%s: the server takes signed requests and belongs to the cloud agents that name it, remove it" $key) -}}{{- end -}}
{{- end -}}
{{- end -}}
{{- /* What the orchestrator image refuses at startup (exit 78, a full outage with `Recreate`) fails the render instead:
       the rules of `toolServers` in docs/api/config.md, orch-config's rules.rs and types.rs `ToolServer`. */ -}}
{{- range $id := list "websearch" "context7" "documents" "messages" -}}
{{- $t := get $.Values.orchestrator.toolServers $id -}}
{{- if $t.enabled -}}
{{- $at := printf "orchestrator.toolServers.%s" $id -}}
{{- $name := toString (default "" $t.name) -}}
{{- if or (regexMatch "^\\s*$" $name) (gt (len (splitList "" $name)) 80) (regexMatch "[[:cntrl:]]" $name) -}}
{{- fail (printf "%s.name must be 1 to 80 characters of one line, not blank (the picker shows it)" $at) -}}
{{- end -}}
{{- $desc := toString (default "" $t.description) -}}
{{- if or (gt (len (splitList "" $desc)) 500) (regexMatch "[[:cntrl:]]" $desc) -}}
{{- fail (printf "%s.description must be at most 500 characters of one line" $at) -}}
{{- end -}}
{{- /* timeoutSecs: 1 to 600, a whole number; 0 is refused, not dropped (hasKey, not `with`). */ -}}
{{- if hasKey $t "timeoutSecs" -}}
{{- $secs := $t.timeoutSecs -}}
{{- /* A values file gives a float64, `--set` an int64. */ -}}
{{- if not (or (kindIs "float64" $secs) (kindIs "int64" $secs) (kindIs "int" $secs)) -}}
{{- fail (printf "%s.timeoutSecs must be a whole number of seconds from 1 to 600, got %v" $at $secs) -}}
{{- end -}}
{{- $secs = float64 $secs -}}
{{- if or (ne (floor $secs) $secs) (lt $secs 1.0) (gt $secs 600.0) -}}
{{- fail (printf "%s.timeoutSecs must be a whole number of seconds from 1 to 600 (the orchestrator refuses anything else at startup), got %v" $at $secs) -}}
{{- end -}}
{{- end -}}
{{- /* protocol: the MCP revision the server speaks; empty is omitted, so an image from before the key still starts. */ -}}
{{- with $t.protocol -}}
{{- if not (has (toString .) (list "legacy" "2026-07-28")) -}}
{{- fail (printf "%s.protocol must be \"legacy\" or \"2026-07-28\" (quote it: an unquoted 2026-07-28 is a date in some YAML tools), got %v" $at .) -}}
{{- end -}}
{{- end -}}
{{- /* agents: ids of agents this chart lists. */ -}}
{{- if $t.agents -}}
{{- if not (kindIs "slice" $t.agents) -}}{{- fail (printf "%s.agents must be a list of agent ids" $at) -}}{{- end -}}
{{- $seenAgents := dict -}}
{{- range $a := $t.agents -}}
{{- if not (hasKey $names (toString $a)) -}}
{{- fail (printf "%s.agents: %q is not the id or an alias of an agent in `agents` (the orchestrator refuses it at startup)" $at (toString $a)) -}}
{{- end -}}
{{- if hasKey $seenAgents (toString $a) -}}{{- fail (printf "%s.agents: %q is listed twice" $at (toString $a)) -}}{{- end -}}
{{- $_ := set $seenAgents (toString $a) true -}}
{{- end -}}
{{- end -}}
{{- /* defaultFor: ids of agents this chart lists, each one `agents` allows, whose new threads start with the server attached. */ -}}
{{- if $t.defaultFor -}}
{{- if not (kindIs "slice" $t.defaultFor) -}}{{- fail (printf "%s.defaultFor must be a list of agent ids" $at) -}}{{- end -}}
{{- $seenDefaults := dict -}}
{{- /* `*` is every agent, those that appear later too (still only the ones `agents` allows): alone, never beside an id. */ -}}
{{- if has "*" (toStrings $t.defaultFor) -}}
{{- if gt (len $t.defaultFor) 1 -}}{{- fail (printf "%s.defaultFor: `*` means every agent and stands alone, remove it or the ids beside it (the orchestrator refuses it at startup)" $at) -}}{{- end -}}
{{- else -}}
{{- range $a := $t.defaultFor -}}
{{- if not (hasKey $names (toString $a)) -}}
{{- fail (printf "%s.defaultFor: %q is not the id or an alias of an agent in `agents` (the orchestrator refuses it at startup)" $at (toString $a)) -}}
{{- end -}}
{{- if and $t.agents (not (has (toString $a) (toStrings $t.agents))) -}}
{{- fail (printf "%s.defaultFor: %q is not in %s.agents, so the server could never be attached for it (the orchestrator refuses it at startup)" $at (toString $a) $at) -}}
{{- end -}}
{{- if hasKey $seenDefaults (toString $a) -}}{{- fail (printf "%s.defaultFor: %q is listed twice" $at (toString $a)) -}}{{- end -}}
{{- $_ := set $seenDefaults (toString $a) true -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- /* tools: the server's own tool names, `<id>__<tool>` at most 64 characters. */ -}}
{{- if $t.tools -}}
{{- if not (kindIs "slice" $t.tools) -}}{{- fail (printf "%s.tools must be a list of tool names" $at) -}}{{- end -}}
{{- $seenTools := dict -}}
{{- range $tool := $t.tools -}}
{{- if or (not (kindIs "string" $tool)) (not (regexMatch "^[A-Za-z0-9-][A-Za-z0-9_-]*$" $tool)) (gt (add (len $id) 2 (len $tool)) 64) -}}
{{- fail (printf "%s.tools: %v is not a tool name the relay can expose (A-Z a-z 0-9 _ -, not starting with _, and %s__<tool> at most 64 characters)" $at $tool $id) -}}
{{- end -}}
{{- if hasKey $seenTools $tool -}}{{- fail (printf "%s.tools: %q is listed twice" $at $tool) -}}{{- end -}}
{{- $_ := set $seenTools $tool true -}}
{{- end -}}
{{- end -}}
{{- /* icon: a small data URI. */ -}}
{{- with $t.icon -}}
{{- if or (not (regexMatch "^data:image/(svg\\+xml|png|webp);base64,[A-Za-z0-9+/=]+$" .)) (gt (len .) 8192) (ne (mod (len (regexReplaceAll "^data:image/[a-z+]+;base64," . "")) 4) 0) -}}
{{- fail (printf "%s.icon must be data:image/(svg+xml|png|webp);base64,... of at most 8 KiB (an icon at a URL is never fetched)" $at) -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- if .Values.orchestrator.toolServers.context7.enabled -}}
{{- if not (regexMatch "^https://[^/@?#[:space:]]+(/[^?#[:space:]]*)?$" (toString .Values.orchestrator.toolServers.context7.url)) -}}
{{- fail "orchestrator.toolServers.context7.url must be an https URL with a host and no user name, password, query or fragment: the key goes in the bearer header, never in the URL" -}}
{{- end -}}
{{- end -}}
{{- if or .Values.orchestrator.toolServers.websearch.enabled .Values.orchestrator.toolServers.context7.enabled .Values.orchestrator.toolServers.documents.enabled .Values.orchestrator.toolServers.messages.enabled -}}
{{- if not (has "thread-tools" .Values.orchestrator.surfaces) -}}
{{- fail "orchestrator.toolServers needs the thread-tools surface in orchestrator.surfaces: the relay is one of its providers (ADR 0024)" -}}
{{- end -}}
{{- end -}}
{{- /* The floor of the orchestrator's stores is PostgreSQL 18 (ADR 0107 decision 4): the orchestrator refuses an older server at its first
       migration and exits 78, so a render that names an older image is refused here first. The major is read from the tag of
       `database.imageName` (`postgresql:18.7-…`, a digest after it ignored); an image whose tag names no major is refused too, since nothing
       could hold it to the floor. Empty is CloudNativePG's own default image, which the chart does not choose. */ -}}
{{- with .Values.database.imageName -}}
{{- $ref := regexReplaceAll "@.*$" (toString .) "" -}}
{{- $name := regexReplaceAll "^.*/" $ref "" -}}
{{- $major := regexFind "^[0-9]+" (regexReplaceAll "^[^:]*:?" $name "") -}}
{{- if not (contains ":" $name) -}}
{{- fail (printf "database.imageName must name the PostgreSQL major in its tag (postgresql:18.7-...), got %q: the orchestrator needs PostgreSQL 18 or later (ADR 0107)" (toString .)) -}}
{{- else if not $major -}}
{{- fail (printf "database.imageName must name the PostgreSQL major in its tag (postgresql:18.7-...), got %q: the orchestrator needs PostgreSQL 18 or later (ADR 0107)" (toString .)) -}}
{{- else if lt (atoi $major) 18 -}}
{{- fail (printf "database.imageName is PostgreSQL %s, below the floor: the orchestrator needs PostgreSQL 18 or later (ADR 0107)" $major) -}}
{{- end -}}
{{- end -}}
{{- /* The databases. `instances` is a whole number (`int` would cut 1.5 to 1 and quietly run no replica) and so is the pooler's; both are checked whether or not the pooler is on, so a wrong
       value is found when it is written and not the day the pooler is turned on. The ceiling is a typo guard (a PVC per instance), not CloudNativePG's. */ -}}
{{- include "agentic.checkWhole" (dict "name" "database.instances" "value" .Values.database.instances "min" 1 "max" 20) -}}
{{- include "agentic.checkWhole" (dict "name" "database.pooler.instances" "value" .Values.database.pooler.instances "min" 1 "max" 20) -}}
{{- /* An external database (README.md, "An external database"): the Secret is named, and nothing that needs a cluster of this release is on. */ -}}
{{- $ext := .Values.database.external -}}
{{- if not (kindIs "bool" $ext.enabled) -}}
{{- fail (printf "database.external.enabled must be true or false, got %q of type %s" (toString $ext.enabled) (kindOf $ext.enabled)) -}}
{{- end -}}
{{- if $ext.enabled -}}
{{- if not (and (kindIs "string" $ext.existingSecret) (regexMatch "^[a-z0-9]([-a-z0-9.]*[a-z0-9])?$" $ext.existingSecret) (le (len $ext.existingSecret) 253)) -}}
{{- fail (printf "database.external.existingSecret must be the name of a Secret in the release's namespace (lower-case letters, digits, - and ., at most 253), got %q: it holds the orchestrator's connection string" (toString $ext.existingSecret)) -}}
{{- end -}}
{{- if not (and (kindIs "string" $ext.uriKey) (regexMatch "^[-._a-zA-Z0-9]+$" $ext.uriKey) (ne $ext.uriKey ".") (ne $ext.uriKey "..")) -}}
{{- fail (printf "database.external.uriKey must be a Secret key (letters, digits, - . _), got %q" (toString $ext.uriKey)) -}}
{{- end -}}
{{- $direct := index $ext "directUriKey" | default "" -}}
{{- if $direct -}}
{{- if not (and (kindIs "string" $direct) (regexMatch "^[-._a-zA-Z0-9]+$" $direct) (ne $direct ".") (ne $direct "..")) -}}
{{- fail (printf "database.external.directUriKey must be a Secret key (letters, digits, - . _) or empty, got %q" (toString $direct)) -}}
{{- end -}}
{{- if eq $direct $ext.uriKey -}}
{{- fail (printf "database.external.directUriKey must not be the key of database.external.uriKey (%q): the pooled URL and the URL of the database itself are two keys; leave directUriKey empty when there is no pooler" $ext.uriKey) -}}
{{- end -}}
{{- end -}}
{{- if .Values.database.pooler.enabled -}}
{{- fail "database.external.enabled needs database.pooler.enabled: false: the Pooler is a CloudNativePG object over a cluster of this release, and there is none; put a pooler in front of the external database and name it in the Secret's URI" -}}
{{- end -}}
{{- if .Values.backup.enabled -}}
{{- fail "database.external.enabled needs backup.enabled: false: the backups are of the cluster of this release, which is not rendered; back up the external database where it is made" -}}
{{- end -}}
{{- if or .Values.chat.enabled .Values.browser.enabled -}}
{{- fail "database.external.enabled needs chat.enabled: false and browser.enabled: false: their database `agent` and its role are made in the cluster of this release, which is not rendered" -}}
{{- end -}}
{{- if or .Values.sharedDatabase.coders .Values.sharedDatabase.coder.enabled -}}
{{- fail "database.external.enabled needs sharedDatabase.coders empty and sharedDatabase.coder.enabled: false: the coders' roles and databases are made in the cluster of this release, which is not rendered; a coder reads its own database through its own `database.existingSecret`" -}}
{{- end -}}
{{- end -}}
{{- if not (kindIs "bool" .Values.database.pooler.enabled) -}}
{{- fail (printf "database.pooler.enabled must be true or false, got %q of type %s" (toString .Values.database.pooler.enabled) (kindOf .Values.database.pooler.enabled)) -}}
{{- end -}}
{{- /* Resources are a map of requests, limits and claims (Kubernetes' ResourceRequirements); a typo such as `limit` would otherwise be an unknown field for the API server at the sync. */ -}}
{{- range $at, $res := dict "database.resources" .Values.database.resources "database.pooler.resources" .Values.database.pooler.resources -}}
{{- if not (kindIs "map" $res) -}}
{{- fail (printf "%s must be a map of requests and limits (empty for none), got %s" $at (kindOf $res)) -}}
{{- end -}}
{{- range $k := keys $res -}}
{{- if not (has $k (list "requests" "limits" "claims")) -}}
{{- fail (printf "%s: %q is not requests, limits or claims" $at $k) -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- /* The pooler's settings. The pool mode is NOT a value (templates/cnpg-pooler.yaml writes `transaction`), and `pool_mode` among the parameters is refused rather than
       overridden. `max_prepared_statements` above 0 is what the orchestrator's named prepared statements need in transaction mode (docs/api/config.md, "Database behind a pooler"): with 0, or
       with the key removed (`null` deletes a default), the first statements of two clients collide on a server connection and the orchestrator fails at boot or under load. */ -}}
{{- $pp := .Values.database.pooler.parameters -}}
{{- if not (kindIs "map" $pp) -}}
{{- fail (printf "database.pooler.parameters must be a map of PgBouncer settings, got %s" (kindOf $pp)) -}}
{{- end -}}
{{- if .Values.database.pooler.enabled -}}
{{- range $k, $v := $pp -}}
{{- if not (regexMatch "^[a-z][a-z0-9_]*$" $k) -}}
{{- fail (printf "database.pooler.parameters: %q is not a PgBouncer setting name (lower case letters, digits and _)" $k) -}}
{{- end -}}
{{- if has $k (list "pool_mode" "poolmode" "poolMode") -}}
{{- fail "database.pooler.parameters: the pool mode is not a value: it is transaction, which the orchestrator's connections are made for (statement mode breaks transactions, and session mode needs no pooler)" -}}
{{- end -}}
{{- if not (or (kindIs "string" $v) (kindIs "float64" $v) (kindIs "int64" $v) (kindIs "int" $v)) -}}
{{- fail (printf "database.pooler.parameters.%s must be a string or a number (a YAML on, off, yes or no is a boolean: write it as a string), got %s" $k (kindOf $v)) -}}
{{- end -}}
{{- end -}}
{{- if not (hasKey $pp "max_prepared_statements") -}}
{{- fail "database.pooler.enabled needs database.pooler.parameters.max_prepared_statements, above 0: the orchestrator's named prepared statements collide on a server connection in transaction mode without it" -}}
{{- end -}}
{{- if not (regexMatch "^[1-9][0-9]*$" (include "agentic.db.pooler.value" (get $pp "max_prepared_statements"))) -}}
{{- fail (printf "database.pooler.parameters.max_prepared_statements must be a whole number above 0 (PgBouncer 1.21 or later; the chart writes 200), got %q: 0 is refused because the orchestrator's named prepared statements then collide on a server connection in transaction mode" (include "agentic.db.pooler.value" (get $pp "max_prepared_statements"))) -}}
{{- end -}}
{{- end -}}
{{- /* The other databases live in that cluster, each with a role whose password is a property of the AWS secret. The coders' (the older
       `sharedDatabase.coder` and `sharedDatabase.coders`) are checked by the helper that reads them. */ -}}
{{- $_ := include "agentic.db.coders" . -}}
{{- if .Values.externalSecrets.enabled -}}
{{- if and .Values.chat.enabled (not .Values.externalSecrets.properties.agentDbPassword) -}}
{{- fail "chat.enabled needs externalSecrets.properties.agentDbPassword: the property of the AWS secret that holds the password of the database role `agent` (agent_db_password)" -}}
{{- end -}}
{{- end -}}
{{- if .Values.sharedDatabase.coder.enabled -}}
{{- if not (regexMatch "^[a-z0-9]([a-z0-9.-]*[a-z0-9])?$" (toString .Values.sharedDatabase.coder.secretName)) -}}
{{- fail "sharedDatabase.coder.secretName must be a Kubernetes Secret name (lower-case letters, digits, - and .)" -}}
{{- end -}}
{{- end -}}
{{- /* Backups of the database cluster to S3 (issue #151, README.md "Backups"). The flag is checked always; the rest is read when they are on. */ -}}
{{- $bk := .Values.backup -}}
{{- if not (kindIs "bool" $bk.enabled) -}}
{{- fail (printf "backup.enabled must be true or false, got %q of type %s" (toString $bk.enabled) (kindOf $bk.enabled)) -}}
{{- end -}}
{{- if $bk.enabled -}}
{{- if not (kindIs "bool" $bk.schedule.immediate) -}}
{{- fail (printf "backup.schedule.immediate must be true or false, got %q of type %s" (toString $bk.schedule.immediate) (kindOf $bk.schedule.immediate)) -}}
{{- end -}}
{{- $bucket := toString $bk.s3.bucket -}}
{{- if not (regexMatch "^[a-z0-9][a-z0-9.-]{1,61}[a-z0-9]$" $bucket) -}}
{{- fail (printf "backup.s3.bucket must be a bucket name of its own (3 to 63 of a-z, 0-9, - and ., a letter or a digit at both ends), got %q" $bucket) -}}
{{- end -}}
{{- /* The rule of orchestrator.artifacts.s3.bucket: on AWS, with no endpoint, a dot in the name breaks the certificate of the virtual-hosted style. Stricter than boto3 may need (unverified). */ -}}
{{- if and (contains "." $bucket) (not $bk.s3.endpoint) -}}
{{- fail (printf "backup.s3.bucket %q has a dot: without an endpoint the bucket is AWS S3's, whose virtual-hosted names do not take one; name the bucket without dots, or set backup.s3.endpoint" $bucket) -}}
{{- end -}}
{{- if and $bk.s3.endpoint (or (not (regexMatch "^https?://[^/@?#]+(/[^@?#]*)?$" (toString $bk.s3.endpoint))) (regexMatch "[\\s\"']" (toString $bk.s3.endpoint))) -}}
{{- fail "backup.s3.endpoint must be an http(s) URL with a host and no credentials, query, fragment, white space or quote, or empty (AWS S3)" -}}
{{- end -}}
{{- /* The prefix is a folder of the bucket's key space: a `.` or `..` segment is a path component that an S3-compatible server or a client may resolve (unverified), so it is refused. */ -}}
{{- if $bk.s3.prefix -}}
{{- if or (not (regexMatch "^[A-Za-z0-9._/-]{1,128}$" (toString $bk.s3.prefix))) (contains ".." (toString $bk.s3.prefix)) -}}
{{- fail "backup.s3.prefix is at most 128 of A-Z, a-z, 0-9, ., _, - and /, with no .. and no segment that is only a dot" -}}
{{- end -}}
{{- range $seg := splitList "/" (toString $bk.s3.prefix) -}}
{{- if eq $seg "." -}}
{{- fail "backup.s3.prefix is at most 128 of A-Z, a-z, 0-9, ., _, - and /, with no .. and no segment that is only a dot" -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- if not (regexMatch "^[a-z0-9-]+$" (toString $bk.s3.region)) -}}
{{- fail "backup.s3.region is required, a region name (eu-central-1; us-east-1 for a server that has none): the sidecar needs one to sign" -}}
{{- end -}}
{{- /* The server name the cluster archives under (`spec.plugins[].parameters.serverName` of the plugin): unset, the cluster's own name. A DNS label, as the cluster's own name is one. */ -}}
{{- if and (not (kindIs "invalid" $bk.serverName)) (not (kindIs "string" $bk.serverName)) -}}
{{- fail (printf "backup.serverName must be a string (empty: the cluster's own name), got %s" (kindOf $bk.serverName)) -}}
{{- end -}}
{{- if and $bk.serverName (not (regexMatch "^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$" (toString $bk.serverName))) -}}
{{- fail (printf "backup.serverName must be a name of at most 63 lower-case letters, digits and -, a letter or a digit at both ends (empty: the cluster's own name), got %q" (toString $bk.serverName)) -}}
{{- end -}}
{{- /* A recovery window of at most 28 days, in days or weeks. The plugin accepts `m` (months) and more; a longer keep is a decision about the testers' data, not a value.
       Why 28: the plugin keeps the newest backup older than the window too and deletes an obsolete one after the next backup, so with a daily backup a window W keeps data
       for about W+1 days and up to W+2; 28 days is "within about 30 days", the sentence testers are given (docs/tester-note.md). */ -}}
{{- $ret := toString $bk.retention -}}
{{- if regexMatch "^[1-9][0-9]*m$" $ret -}}
{{- fail (printf "backup.retention %q: the unit m (months) is refused, a month is 30 or 31 days; write the days (28d) or the weeks (4w), at most 28 days" $ret) -}}
{{- end -}}
{{- if not (regexMatch "^[1-9][0-9]{0,2}[dw]$" $ret) -}}
{{- fail (printf "backup.retention must be a whole number of days or weeks, 1 or more, such as 28d or 4w (at most 28 days), got %q" $ret) -}}
{{- end -}}
{{- $n := int (trimSuffix "d" (trimSuffix "w" $ret)) -}}
{{- if gt (ternary $n (mul $n 7) (hasSuffix "d" $ret)) 28 -}}
{{- fail (printf "backup.retention %q is more than 28 days: the backups hold the people's threads, and with the daily backup the data leaves them within about 30 days, which the tester note promises (docs/tester-note.md); the window is at most 28 days" $ret) -}}
{{- end -}}
{{- /* CloudNativePG's schedule has SIX fields, seconds first; a Unix crontab line of five is not one. */ -}}
{{- $cron := toString $bk.schedule.cron -}}
{{- $fields := regexSplit "\\s+" (trim $cron) -1 -}}
{{- if ne (len $fields) 6 -}}
{{- fail (printf "backup.schedule.cron must have six fields, seconds first (\"0 17 3 * * *\" is 03:17:00 every day), got %d in %q" (len $fields) $cron) -}}
{{- end -}}
{{- range $f := $fields -}}
{{- if not (regexMatch "^[0-9A-Za-z*/,?-]+$" $f) -}}
{{- fail (printf "backup.schedule.cron: %q is not a cron field (digits, letters, * / , - ? only)" $f) -}}
{{- end -}}
{{- end -}}
{{- if not (has (toString $bk.wal.compression) (list "bzip2" "gzip" "lz4" "snappy" "xz" "zstd")) -}}
{{- fail (printf "backup.wal.compression must be one of bzip2, gzip, lz4, snappy, xz, zstd, got %q" (toString $bk.wal.compression)) -}}
{{- end -}}
{{- if not (has (toString $bk.data.compression) (list "bzip2" "gzip" "snappy")) -}}
{{- fail (printf "backup.data.compression must be one of bzip2, gzip, snappy (the base backup's: fewer than the WAL's), got %q" (toString $bk.data.compression)) -}}
{{- end -}}
{{- /* The sidecar's environment is for settings, not secrets: a credential has its Secret. */ -}}
{{- if not (kindIs "slice" $bk.sidecar.env) -}}
{{- fail "backup.sidecar.env must be a list of { name, value }" -}}
{{- end -}}
{{- $seenEnv := dict "AWS_DEFAULT_REGION" true -}}
{{- range $i, $e := $bk.sidecar.env -}}
{{- if not (kindIs "map" $e) -}}
{{- fail (printf "backup.sidecar.env[%d] must be a map with name and value" $i) -}}
{{- end -}}
{{- range $k, $_v := $e -}}
{{- if not (has $k (list "name" "value")) -}}
{{- fail (printf "backup.sidecar.env[%d]: %q is not a key (name and value are; a value from a Secret is not allowed here)" $i $k) -}}
{{- end -}}
{{- end -}}
{{- if not (regexMatch "^[A-Z][A-Z0-9_]*$" (toString $e.name)) -}}
{{- fail (printf "backup.sidecar.env[%d].name must be upper-case letters, digits and _, got %q" $i (toString $e.name)) -}}
{{- end -}}
{{- if regexMatch "(SECRET|KEY|TOKEN|PASSWORD)" (toString $e.name) -}}
{{- fail (printf "backup.sidecar.env[%d].name %q looks like a secret: the credentials are the Secret %s-db-backup, never a value" $i (toString $e.name) (include "agentic.fullname" $)) -}}
{{- end -}}
{{- if hasKey $seenEnv (toString $e.name) -}}
{{- fail (printf "backup.sidecar.env[%d].name %q is set already (AWS_DEFAULT_REGION is backup.s3.region; a name may be listed once)" $i (toString $e.name)) -}}
{{- end -}}
{{- $_ := set $seenEnv (toString $e.name) true -}}
{{- if not (kindIs "string" $e.value) -}}
{{- fail (printf "backup.sidecar.env[%d].value must be a string, got %s" $i (kindOf $e.value)) -}}
{{- end -}}
{{- end -}}
{{- if not (kindIs "map" $bk.sidecar.resources) -}}
{{- fail "backup.sidecar.resources must be a map with requests and limits" -}}
{{- end -}}
{{- range $k, $_v := $bk.sidecar.resources -}}
{{- if not (has $k (list "requests" "limits")) -}}
{{- fail (printf "backup.sidecar.resources: %q is not a key (requests and limits are)" $k) -}}
{{- end -}}
{{- end -}}
{{- /* The credentials: two properties of the AWS secret that are the backup bucket's own. */ -}}
{{- if .Values.externalSecrets.enabled -}}
{{- $idProp := toString .Values.externalSecrets.properties.backupS3AccessKeyId -}}
{{- $keyProp := toString .Values.externalSecrets.properties.backupS3SecretAccessKey -}}
{{- if or (not $idProp) (not $keyProp) -}}
{{- fail "backup.enabled needs externalSecrets.properties.backupS3AccessKeyId and backupS3SecretAccessKey: the properties of the AWS secret that hold the backup bucket's access key (backup_s3_access_key_id, backup_s3_secret_access_key); add them to the AWS secret before the sync" -}}
{{- end -}}
{{- if eq $idProp $keyProp -}}
{{- fail (printf "externalSecrets.properties.backupS3AccessKeyId and backupS3SecretAccessKey are both %q: the key id and the secret key are two values" $idProp) -}}
{{- end -}}
{{- if or (has $idProp (list (toString .Values.externalSecrets.properties.artifactsS3AccessKeyId) (toString .Values.externalSecrets.properties.artifactsS3SecretAccessKey))) (has $keyProp (list (toString .Values.externalSecrets.properties.artifactsS3AccessKeyId) (toString .Values.externalSecrets.properties.artifactsS3SecretAccessKey))) -}}
{{- fail "externalSecrets.properties.backupS3* must not be the artifacts' properties: the orchestrator's pod reads those, and the backups' credentials (which can delete them) are the database backups' own" -}}
{{- end -}}
{{- end -}}
{{- /* A coder's Secret must not be the one of the backups' credentials (the same Kind, the same namespace). */ -}}
{{- range $c := (include "agentic.db.coders" . | fromYamlArray) -}}
{{- if eq $c.secretName (include "agentic.secret.dbBackup" $) -}}
{{- fail (printf "sharedDatabase.coders: the Secret name %q is the backups' credentials Secret (backup.enabled)" $c.secretName) -}}
{{- end -}}
{{- end -}}
{{- end -}}
{{- end -}}

{{/* A whole number in a range, or the render fails: call with (dict "name" "a.b" "value" $v "min" 1 "max" 10). A values file gives a float64, `--set` an int64. */}}
{{- define "agentic.checkWhole" -}}
{{- $v := .value -}}
{{- if not (or (kindIs "float64" $v) (kindIs "int64" $v) (kindIs "int" $v)) -}}
{{- fail (printf "%s must be a whole number from %d to %d, got %v" .name (int64 .min) (int64 .max) $v) -}}
{{- end -}}
{{- $f := float64 $v -}}
{{- if or (ne (floor $f) $f) (lt $f (float64 .min)) (gt $f (float64 .max)) -}}
{{- fail (printf "%s must be a whole number from %d to %d, got %v" .name (int64 .min) (int64 .max) $v) -}}
{{- end -}}
{{- end -}}

{{/*
A list of exact origins, or the render fails: call with (dict "name" "a.b" "origins" $list). The rules of `orchestrator.cors.allowedOrigins`
(scheme://host[:port], lower case, no path, never *, http:// only for this machine, no default port) and no origin twice: the files host's
proxy compares each with the request's Origin header, exactly, and a `*` there would be a wildcard.
*/}}
{{- define "agentic.checkOrigins" -}}
{{- if not (kindIs "slice" .origins) -}}
{{- fail (printf "%s must be a list of origins" .name) -}}
{{- end -}}
{{- $seen := dict -}}
{{- range .origins -}}
{{- if or (not (kindIs "string" .)) (not (regexMatch "^[a-z][a-z0-9+.-]*://[a-z0-9.-]+(:[0-9]{1,5})?$" .)) -}}
{{- fail (printf "%s: %v is not one exact origin (scheme://host[:port], lower case, no path, no trailing slash, never *)" $.name .) -}}
{{- end -}}
{{- if and (hasPrefix "http://" .) (not (regexMatch "^http://(localhost|127\\.[0-9]{1,3}\\.[0-9]{1,3}\\.[0-9]{1,3}|[a-z0-9.-]+\\.localhost)(:[0-9]{1,5})?$" .)) -}}
{{- fail (printf "%s: %v is http:// off this machine; a browser reads files from an https origin (http:// is taken for localhost, a loopback address or a name under .localhost)" $.name .) -}}
{{- end -}}
{{- if or (regexMatch "^http://[^/]+:80$" .) (regexMatch "^https://[^/]+:443$" .) -}}
{{- fail (printf "%s: %v names its scheme's default port, which a browser leaves out of Origin: write it without the port" $.name .) -}}
{{- end -}}
{{- if hasKey $seen . -}}
{{- fail (printf "%s: %v is listed twice" $.name .) -}}
{{- end -}}
{{- $_ := set $seen . true -}}
{{- end -}}
{{- end -}}

{{/* The example alert rules (values.yaml, `alerts`). */}}
{{- define "agentic.validateAlerts" -}}
{{- $a := .Values.alerts -}}
{{- if not (kindIs "bool" $a.enabled) -}}
{{- fail (printf "alerts.enabled must be true or false, got %v" $a.enabled) -}}
{{- end -}}
{{- $labels := default dict $a.labels -}}
{{- if not (kindIs "map" $labels) -}}
{{- fail (printf "alerts.labels must be a map of labels, got %s" (kindOf $labels)) -}}
{{- end -}}
{{- range $k, $v := $labels -}}
{{- if or (hasPrefix "app.kubernetes.io/" $k) (eq $k "helm.sh/chart") -}}
{{- fail (printf "alerts.labels: %q is a label the chart sets" $k) -}}
{{- end -}}
{{- if not (kindIs "string" $v) -}}
{{- fail (printf "alerts.labels: the value of %q must be a string, got %v" $k $v) -}}
{{- end -}}
{{- end -}}
{{- include "agentic.checkRatio" (dict "name" "alerts.dispatcherSlots.threshold" "value" $a.dispatcherSlots.threshold) -}}
{{- include "agentic.checkRatio" (dict "name" "alerts.dbPool.threshold" "value" $a.dbPool.threshold) -}}
{{- include "agentic.checkRatio" (dict "name" "alerts.runPodQuota.threshold" "value" $a.runPodQuota.threshold) -}}
{{- include "agentic.checkRatio" (dict "name" "alerts.cpuThrottling.threshold" "value" $a.cpuThrottling.threshold) -}}
{{- if not (kindIs "bool" $a.cpuThrottling.enabled) -}}
{{- fail (printf "alerts.cpuThrottling.enabled must be true or false, got %v" $a.cpuThrottling.enabled) -}}
{{- end -}}
{{- if and $a.cpuThrottling.enabled (not $a.enabled) -}}
{{- fail "alerts.cpuThrottling.enabled needs alerts.enabled: the rule is part of the chart's PrometheusRule, which is not rendered" -}}
{{- end -}}
{{- include "agentic.checkWhole" (dict "name" "alerts.outboxAge.seconds" "value" $a.outboxAge.seconds "min" 1 "max" 86400) -}}
{{- range $name := list "hopEvent" "hopFirstByte" -}}
{{- $hop := (get $a $name).seconds -}}
{{- if or (not (or (kindIs "float64" $hop) (kindIs "int64" $hop))) (le (float64 $hop) 0.0) (gt (float64 $hop) 10.0) -}}
{{- fail (printf "alerts.%s.seconds must be a number above 0 and at most 10, got %v" $name $hop) -}}
{{- end -}}
{{- end -}}
{{- range $name := list "dispatcherSlots" "outboxAge" "dbPool" "hopEvent" "hopFirstByte" "cpuThrottling" "runPodQuota" -}}
{{- $for := (get $a $name).for -}}
{{- if or (not (kindIs "string" $for)) (not (regexMatch "^[0-9]+(s|m|h)$" $for)) (regexMatch "^0+[a-z]$" $for) -}}
{{- fail (printf "alerts.%s.for must be a whole number above zero and a unit (s, m or h), for example 5m, got %v" $name $for) -}}
{{- end -}}
{{- end -}}
{{- $q := $a.runPodQuota -}}
{{- if not (kindIs "bool" $q.enabled) -}}
{{- fail (printf "alerts.runPodQuota.enabled must be true or false, got %v" $q.enabled) -}}
{{- end -}}
{{- if and $q.enabled (not $a.enabled) -}}
{{- fail "alerts.runPodQuota.enabled needs alerts.enabled: the rule is part of the chart's PrometheusRule, which is not rendered" -}}
{{- end -}}
{{- if and $q.enabled (not $q.namespace) -}}
{{- fail "alerts.runPodQuota.enabled needs alerts.runPodQuota.namespace: the namespace of the run pods' ResourceQuota (without it the rule would watch every quota of the cluster)" -}}
{{- end -}}
{{- /* Both are written inside a PromQL string: a quote or a brace would change the expression. */ -}}
{{- if and $q.namespace (not (and (kindIs "string" $q.namespace) (regexMatch "^[a-z0-9]([-a-z0-9]*[a-z0-9])?$" (toString $q.namespace)))) -}}
{{- fail (printf "alerts.runPodQuota.namespace must be a Kubernetes namespace name, got %v" $q.namespace) -}}
{{- end -}}
{{- if not (and (kindIs "string" $q.resource) (regexMatch "^[a-z0-9]([-a-z0-9./]*[a-z0-9])?$" (toString $q.resource))) -}}
{{- fail (printf "alerts.runPodQuota.resource must be a ResourceQuota resource name such as pods or requests.cpu, got %v" $q.resource) -}}
{{- end -}}
{{- end -}}

{{/* A share above 0 and at most 1, or the render fails: call with (dict "name" "a.b" "value" $v). At 0 a rule always fires; above 1 (90 for 90 %) it never does. */}}
{{- define "agentic.checkRatio" -}}
{{- $v := .value -}}
{{- if not (or (kindIs "float64" $v) (kindIs "int64" $v) (kindIs "int" $v)) -}}
{{- fail (printf "%s must be a number above 0 and at most 1 (0.9 is 90 percent), got %v" .name $v) -}}
{{- end -}}
{{- if or (le (float64 $v) (float64 0)) (gt (float64 $v) (float64 1)) -}}
{{- fail (printf "%s must be a number above 0 and at most 1 (0.9 is 90 percent), got %v" .name $v) -}}
{{- end -}}
{{- end -}}
