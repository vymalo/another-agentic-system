# Replace a lost cluster: steps 4 and 5

Part of [Restore the database](../restore-the-database.md), after [steps 1 to 3](replace.md).

4. **Have the `ObjectStore` and credentials in the namespace** (`get objectstore another-agentic-db`, `get secret another-agentic-db-backup`). If pruned, with the sync stopped:
   ```sh [terminal]
   helm template another-agentic-system deploy/chart -n another-agentic-system -f values.yaml \
     -s templates/cnpg-backup.yaml | kubectl -n another-agentic-system apply -f -
   ```
5. **Restore**: apply your copy and wait for `Cluster in healthy state`. `Expected empty archive` means the name was not new.

Next: [steps 6 to 10](hand-back.md).
