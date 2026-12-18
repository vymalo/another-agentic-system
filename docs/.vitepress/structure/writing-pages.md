# Writing pages

Part of [the structure](../STRUCTURE.md). A page is read in layers; the reader stops when they have enough.

- **Lead with what a reader needs, in a few lines.** The first screen says what the thing is and what to do.
- **A page is at most 400 tokens** (characters divided by 4). Split the rest into a folder beside it; the page becomes an index of its parts.
- **Detail goes in `::: in-depth`**, a block closed until opened, with a plain-text title (`::: in-depth Why a row that dies is never lost`; default "In depth"). Blocks nest, each closed by its own `:::`; a code fence inside is left alone. Inside VitePress's own `::: tip` or `::: details`, write the outer marker longer (`:::: tip` … `::::`). It is a native `<details>`. A block cannot sit in a table cell. It shows as literal text on GitHub.
- **A sidebar label is at most 40 characters.** A longer first heading takes `sidebarTitle: "0103 · Own agents kept ready"` in its front matter (quoted, no escapes; the reader is not a full YAML parser). It shortens the heading and keeps its key nouns. The `<title>` and heading stay as written, which is why the key is not `title`. `config.ts` fails the build naming a longer label.
