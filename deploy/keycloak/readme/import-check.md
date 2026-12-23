# The import check

Part of the [Keycloak README](../README.md), after [the files](files.md).

The six exports and the partial import import as written into Keycloak 26.6.1, home-os's operator version (*verified locally 2026-10-11*). `cargo xtask ci keycloak-import-check` makes a throwaway realm `import-check` (never `vymalo`) and imports them. It reads back the public clients' security settings and asks for the desktop loopback redirect on two ports. It also checks that Android and iOS accept only their claimed callback. It checks [the dashboard's roles](platform-roles.md) in the web client's access token. It also checks that a realm which already has `admin` gains no permission. CI repeats it in `deploy.yml`'s `keycloak-import` job.

Keep a client's `description` under 255 characters: a longer one makes *Import client* fail with an unknown error. Console labels are from memory (*unverified*); the settings matter.
