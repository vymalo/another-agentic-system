# The command `owners migrate`

```text
orchestrator owners migrate [--revert] [--allow-unmapped] [--config <file>]
```

Moves every `owner` column from the e-mail to the identity provider's `sub` through `owner_sub_map`. It is operator-driven: nothing moves at boot. It reads only `database.url`, applies the thread store's migrations, then runs `orch_owner_move()` (migration `0042`) in one transaction. A failure moves nothing; a second run moves nothing.

**Before.** Start the service once, with `secrets` if configured, so the secrets store's tables exist. Run [`owners report`](owners-report.md). While any owner has no `sub` the command refuses (exit `75`, prints the report) unless `--allow-unmapped` says you decided those rows. An owner not in the map is left as is, and `left` lists it.

**Stop the service for the move.** The command reads the report, then moves, in separate statements. A running service can write a new e-mail owner in between. Stop it, run the move, then run [`owners report`](owners-report.md) again before you start it.

**Revert.** `--revert` reads the map the other way. It is refused (exit `70`) when one `sub` has more than one e-mail, since the merge cannot be undone per row. Narrow the map to one e-mail per `sub` and run again.

**Output.** One JSON line: `moved` per relation, `total`, `left`.

```json
{"reverted":false,"moved":[{"relation":"threads","moved":10}],"total":10,"left":[]}
```

| Exit | Meaning |
|---|---|
| `0` | the move (or revert) ran |
| `2` | usage error (clap) |
| `69` | database unreachable: run again |
| `70` | revert met a `sub` with several e-mails, migrations do not match, or internal error |
| `75` | nothing moved: owners without `sub`; decide or pass `--allow-unmapped` |
| `78` | configuration |
