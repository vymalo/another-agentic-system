# Every key: cloudAgents limit

| Key | Meaning |
|---|---|
| `limit` | optional: the most cloud agents a person may have, by the tier the edge stamps |
| `limit.tierHeader` | the edge stamp's header that carries the tier: lower case, `x-` then letters, digits and `-`; not a header of the person's identity (`x-edge-sub` and the like) |
| `limit.tiers` | the limit of each tier, at least 1 each; a tier is 1 to 64 of `a-z`, `0-9`, `.`, `_`, `-` |
| `limit.unknown` | the limit of a person whose tier is not in `tiers` or who has none, at least 1: a tier that cannot be read gets it (fail closed) |
