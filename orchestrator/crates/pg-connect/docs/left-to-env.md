# What the URL leaves to the environment

`PgOptions::left_to_the_environment(url)` names the first part that `url.parse()` takes from a `PG*` variable, the password file or the OS user, or `None`. The parts are host, port, user, password, database, `sslmode`, and `sslrootcert` under `verify-ca` or `verify-full`. A caller whose string is also read by a client that reads only the URL (adam-rs's `adam-postgres`, `orch-agent-adam`'s notifier) refuses such a string. So the two never reach different servers. It returns a part's name, never a value.
