# Desktop app

The chat in a window of its own ([ADR 0047](../../docs/architecture/09-architecture-decisions.md)):
the web's static export ([`web/README.md`, "Static export"](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#static-export)) packed into a [Tauri 2](https://v2.tauri.app/)
app. It is the same UI, the same API and the same tokens as the browser web in browser mode
([ADR 0054](../../docs/architecture/09-architecture-decisions.md)); only the sign-in and the address
of the API differ. The release pipeline builds macOS (Apple Silicon and Intel) and Linux (x86_64 and arm64); Windows is deliberately not distributed.

The files of the app are in [paths](readme/paths.md).


## Parts

- [Build](readme/build.md)
- [What the deployment needs](readme/what-the-deployment-needs.md)
- [Signing in](readme/signing-in.md)
- [Tests](readme/tests.md)
- [Release and installation](readme/release-and-installation.md)
- [Not yet](readme/not-yet.md)
