# Updating the CRD schemas

Part of the [schemas](README.md).

```sh
C=<catalog commit>
for f in postgresql.cnpg.io/cluster_v1.json postgresql.cnpg.io/database_v1.json postgresql.cnpg.io/pooler_v1.json postgresql.cnpg.io/scheduledbackup_v1.json \
         barmancloud.cnpg.io/objectstore_v1.json external-secrets.io/externalsecret_v1.json traefik.io/middleware_v1alpha1.json \
         monitoring.coreos.com/prometheusrule_v1.json; do
  curl -fsSL -o "deploy/chart/tests/schemas/$f" "https://raw.githubusercontent.com/datreeio/CRDs-catalog/$C/$f"
done
```

To update, pick a newer catalog commit and fetch the same paths. A new custom resource the chart renders needs its schema here: kubeconform fails on a kind with none.

To update, pick a newer catalog commit and fetch the same paths. A new custom resource the chart renders needs its schema here: kubeconform fails on a kind with none.
