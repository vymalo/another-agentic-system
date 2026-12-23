# Every key: database

| Key | Type, default | Replaces |
|---|---|---|
| `database.url` | **secret** (required) | `DATABASE_URL` |
| `database.directUrl` | **secret**, none; never the same text as `database.url` (exit 78 naming the key) | `DATABASE_DIRECT_URL` |
| `database.pool.maxConnections` | ≥ 2, `10` | `DATABASE_POOL_MAX_CONNECTIONS` |
| `database.maxConnections` | ≥ 2; the **alias** of `database.pool.maxConnections` (the new name is preferred); both set to different numbers is an error naming this key | `DATABASE_MAX_CONNECTIONS` |

**One database per install.** Two installs may share a PostgreSQL server, but not one database, even in different schemas. PostgreSQL keeps one copy of the `btree_gin` extension per database. It belongs to the schema of the first install, so dropping that schema with `CASCADE` also drops the search indexes of the second.
