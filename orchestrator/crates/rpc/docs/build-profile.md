# Build profile

The workspace `Cargo.toml` builds this crate with `opt-level = 1` in the `dev` profile (`[profile.dev.package.orch-rpc]`), which `test` inherits. The generated dispatcher has a frame of about 600 KiB at `opt-level = 0`, growing with each procedure; at level 1 it is much smaller. This is a second guard beside the handler's own task, not a replacement.

The cost is a slower debug build of this one crate (about 40 s more after a change to it). Release builds, and so the e2e image, are already optimised.
