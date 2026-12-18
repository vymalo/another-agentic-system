# The injector's objects

Part of [the model-credential injector](../model-injector.md).

[`deploy/chart/templates/injector.yaml`](../../../deploy/chart/templates/injector.yaml) renders these objects, all optional:

| Object | Its part |
|---|---|
| `Gateway`, `EnvoyProxy`, `ClientTrafficPolicy` | Agent Router's Gateway on Envoy Gateway. `ClusterIP`, no Ingress |
| `Backend` (+ `BackendTLSPolicy` for https), `AIServiceBackend`, `AIGatewayRoute` | The model endpoint, selected by `injector.modelHeader: injector.model` |
| `Authorino`, `AuthConfig` | The external authorizer: authenticate the pod, look up the lease, read the balance, stamp the headers |
| `SecurityPolicy` (`extAuth.grpc`) | Applies Authorino to the generated `HTTPRoute`, not the whole Gateway |
| `EnvoyExtensionPolicy` (Lua) | Refuses a spent balance with `402` and removes the balance header |
| `ExternalSecret` x2 | The injector's broker token and the ledger's shared secret, by AWS property name |
