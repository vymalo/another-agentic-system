# What you need

Part of [Local development](../README.md).

| | |
|---|---|
| Docker Compose | v2; **v2.24.4+** for `compose.live.yaml` (its `!override` tag; from Docker's docs, *not run* on that release; the stack was checked with v5.1.1) |
| Disk and memory | about 10 GB free disk and 8 GB for Docker: the coder image is 2.9 GB, Rust and web builds add more (*an estimate*) |
| CPU | `linux/amd64`. The coder image has no arm64 build; `compose.yaml` names the platform, so Apple Silicon runs it under emulation (slower; enable emulation in Docker) |
| Host tools | `curl`, `jq`, `git`, `openssl` for the scenario scripts; `ss`, `netstat` or `lsof` for `cargo xtask check ports`; `node` 22+ for `cargo xtask dev e2e locale-real` (it builds its run body with the web's own TypeScript builder) |
