# Build profile

The workspace `Cargo.toml` builds this crate with `opt-level = 1` in the `dev` profile (`[profile.dev.package.orch-rpc]`), which `test` inherits. Each module's generated dispatcher has a frame of 137 to 229 KiB at `opt-level = 0`. It grows with the module's procedures. At level 1 it is about 1.4 KiB. Before the split, one dispatcher held every chat procedure: 734 KiB at level 0. This is a second guard beside the handler's own task, not a replacement.

The cost is a slower debug build of this one crate (about 40 s more after a change to it). Release builds, and so the e2e image, are already optimised.
