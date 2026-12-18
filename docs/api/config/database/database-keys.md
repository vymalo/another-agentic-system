# Every key: database

| Key | Type, default | Replaces |
|---|---|---|
| `database.url` | **secret** (required) | `DATABASE_URL` |
| `database.directUrl` | **secret**, none; never the same text as `database.url` (exit 78 naming the key) | `DATABASE_DIRECT_URL` |
| `database.pool.maxConnections` | ≥ 2, `10` | `DATABASE_POOL_MAX_CONNECTIONS` |
| `database.maxConnections` | ≥ 2; the **alias** of `database.pool.maxConnections` (the new name is preferred); both set to different numbers is an error naming this key | `DATABASE_MAX_CONNECTIONS` |
