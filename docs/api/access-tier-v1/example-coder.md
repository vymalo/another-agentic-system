# Access tier: example, adam's coder

Part of [access tier (v1)](../access-tier-v1.md).

How adam's coder maps its tools onto the tiers, the owner's choice. It is an example of an agent's own mapping, not part of the contract. On renaming and deleting repositories: "Even renaming or deleting repos should be allowed, but only via bypass tier."

| Tier | The coder |
|---|---|
| `plan` | Read-only tools, and a plan as the answer |
| `edits` | Edit files, commit, push branches, open pull requests. No merge, creation, rename or delete. The consent form for a repository the person did not name stays |
| `auto` (adam's default) | `edits`, plus `merge_pull_request` and `create_repository`. A bare repository name the person writes counts as named, so no form. No rename, no delete |
| `bypass` | `auto`, plus `rename_repository` and `delete_repository`, and no consent form |

GitHub's branch protection and the App's granted permissions apply at every tier.
