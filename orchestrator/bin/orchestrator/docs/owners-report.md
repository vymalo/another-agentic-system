# The command `owners report`

```text
orchestrator owners report [--config <file>]
```

The dry run of the owner-key migration. For every relation with an `owner` column it reports how many rows the e-mail to `sub` map (`owner_sub_map`, migration `0041`) holds. It also lists each owner the map lacks. It moves and writes nothing, so it is safe on a live database. Run it before [`owners migrate`](owners-migrate.md).

- **Config.** `--config` (or `ORCH_CONFIG_FILE`) and `--log-format`. Only `database.url` is read. It applies the store's migrations first.
- **The map.** `owner_sub_map (email text PRIMARY KEY, sub text NOT NULL)` is operator data, loaded from the identity provider's export. No row is guessed. Two addresses may share one `sub`; the migration merges them. Load `sub` as the orchestrator reads the claim: trimmed and lower-cased.
- **Output.** One JSON line on stdout; `complete` is true only when `unmapped` is empty.
- **Rows with no owner.** A relation's `unmapped` count also holds its rows with no owner, which the list does not name. So `complete` can be true while a relation shows `unmapped` above 0.

```json
{"complete":false,"relations":[{"relation":"threads","total":12,"mapped":10,"unmapped":2}],"unmapped":[{"owner":"old@example.com","relation":"threads","rows":2}]}
```

| Exit | Meaning |
|---|---|
| `0` | the map holds every owner |
| `2` | usage error (clap) |
| `69` | database unreachable: run again |
| `70` | migration history does not match this build, or internal error |
| `75` | some owners have no `sub`: decide them, run again |
| `78` | configuration |
