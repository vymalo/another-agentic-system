# Prompts, and keys that select an implementation

- **A prompt is read once, at startup.** `tasks.<task>.system` is `{ inline: TEXT }` or `{ file: PATH }`, UTF-8, 1 to 4096 bytes once the space around it is cut. Empty or longer is exit 78 naming the key and file, never the text. A change needs a restart. `--print-config` shows the reference, never the text.
- **A key that selects an implementation** (`artifacts.store`, `secrets.store`, `auth.mode`, a surface in `server.surfaces`) names only what this build compiled in. Anything else is exit 78 naming the Cargo feature.
