# The leaf's render checks

Part of the [chart](README.md), after [the leaf](leaf.md). `cargo xtask chart render-check` asserts:

- The pod runs as `orchestrator.serviceAccount.name` and never automounts the API token.
- With the leaf on: one projected token for the audience at the default path, `leaf.source: issuer`, and no key anywhere. With it off: none of that.
- Refused: a missing issuer address, an audience that is not one word, tasks with no leaf, and the provisioner's old service account key. A signing proxy for utility calls is refused too.
