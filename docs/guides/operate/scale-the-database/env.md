# How the Deployment builds the two URLs

Part of [Scale the database](../scale-the-database.md). With the pooler on, the orchestrator cannot use the app Secret's `uri` key, which names the cluster's own host. It builds both URLs from that Secret's `username`, `password` and `dbname` (the pooler's Service is `<fullname>-db-pooler`):

```yaml
- { name: ORCH_DB_USER,     valueFrom: { secretKeyRef: { name: another-agentic-db-app, key: username } } }
- { name: ORCH_DB_PASSWORD, valueFrom: { secretKeyRef: { name: another-agentic-db-app, key: password } } }
- { name: ORCH_DB_NAME,     valueFrom: { secretKeyRef: { name: another-agentic-db-app, key: dbname } } }
- name: ORCH_DB_POOLED_URL      # database.url: { env: ORCH_DB_POOLED_URL }
  value: "postgresql://$(ORCH_DB_USER):$(ORCH_DB_PASSWORD)@another-agentic-db-pooler.my-namespace.svc:5432/$(ORCH_DB_NAME)"
- name: ORCH_DB_DIRECT_URL      # database.directUrl: { env: ORCH_DB_DIRECT_URL }
  value: "postgresql://$(ORCH_DB_USER):$(ORCH_DB_PASSWORD)@another-agentic-db-rw.my-namespace.svc:5432/$(ORCH_DB_NAME)"
```

Why it is safe:

- **No secret is in a ConfigMap or the Deployment.** The ConfigMap holds two `{ env: … }` references; the kubelet fills `$(…)` from the variables declared above them, so the three Secret keys come first. An undefined `$(NAME)` stays as text and fails to log in.
- **No escaping.** CloudNativePG makes the password 64 characters of `a-zA-Z0-9`. A password you set yourself must be as plain; the render cannot see it.
- **No second credential:** the pooler uses the role's password through `auth_query`.
