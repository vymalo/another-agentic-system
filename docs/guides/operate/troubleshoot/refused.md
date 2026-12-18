# A refused value or configuration

Part of [Troubleshoot](../troubleshoot.md). Two refusals, both failing closed:

- the render fails (`helm lint`, `helm template`, the sync) with a sentence naming the key, such as `edge.enabled: false needs ingress.enabled: false: …` ([`_validate.tpl`](../../../../deploy/chart/templates/_validate.tpl));
- the pod starts and exits **`78`**, its log naming the key ([`main.rs`](../../../../orchestrator/bin/orchestrator/src/main.rs)).

**An image older than a configuration key refuses that key.** Turn a new option on only once `orchestrator.image.tag` is at or after the commit that added it. Otherwise the pod exits `78` and, with `Recreate`, takes the orchestrator down ([the pinned image](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-pinned-orchestrator-image)).

**Fix.** Read the key. For a bad combination, change the value named. For a key the image does not know, **bump the tag first**, turn the option on in the next sync:

```sh [terminal]
cargo xtask chart bump-tag deploy/chart/values.yaml orchestrator sha-abc1234
```

Every key, default and refusal: [Values](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#values).
