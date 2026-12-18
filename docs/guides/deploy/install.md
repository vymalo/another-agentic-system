# 5. Install and check

Part of [Deploy to a cluster](../deploy.md). **Unverified.** Point your DNS name at the ingress, then:

```sh [terminal]
helm install another-agentic-system deploy/chart --namespace another-agentic-system --create-namespace \
  -f my-values.yaml
```

## Check it works

Each `wait` should end with `condition met`; the third waits for the `Database`'s `status.applied`.

```sh [terminal]
kubectl -n another-agentic-system wait --for=condition=Ready externalsecret --all --timeout=5m
kubectl -n another-agentic-system wait --for=condition=Ready cluster.postgresql.cnpg.io/another-agentic-db --timeout=10m
kubectl -n another-agentic-system wait --for=jsonpath='{.status.applied}'=true \
  database.postgresql.cnpg.io/another-agentic-db-agent --timeout=5m
kubectl -n another-agentic-system wait --for=condition=Available deployment --all --timeout=10m
kubectl -n another-agentic-system get certificate,ingress
```

Expect five available Deployments (`another-agentic-` plus `orchestrator`, `web`, `oauth2-proxy`, `edge`, `chat`) and a ready certificate. From outside:

```sh [terminal]
curl -sS https://agentic.example.com/edge-healthz
curl -sS -o /dev/null -w '%{http_code}\n' https://agentic.example.com/api/me
curl -sS -o /dev/null -w '%{http_code} %{redirect_url}\n' https://agentic.example.com/
```

Expect `ok`, `401` (no session), then `302` to `/oauth2/start`.

In a browser, sign in as the user of [step 2](keycloak.md). `/api/me` shows your `user`, `roles` with `user`, and non-empty `permissions` and `agents`. Message **Chat**: the first call to your model.
