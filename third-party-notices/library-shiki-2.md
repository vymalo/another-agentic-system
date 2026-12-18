# Library: shiki, continued

Part of [Library: shiki](library-shiki.md).

- **What of it ships:** the highlighter with its **JavaScript regex engine**. The WebAssembly engine is never imported. It also ships 14 grammars, each loaded on first use: Rust, TypeScript, TSX, JavaScript, JSX, JSON, Bash, Python, SQL, Go, diff, Dockerfile, HTML and CSS. The grammars are TextMate grammars of their own upstream projects (not shiki's work). [`third-party-licenses/shiki-grammars-MIT-Apache-TextMate.txt`](../third-party-licenses/shiki-grammars-MIT-Apache-TextMate.txt) names each upstream and carries its licence text. The licences are MIT for Rust, TypeScript, TSX, JavaScript, JSX, JSON, Bash, Python, SQL, Go and CSS. They are the TextMate Bundle License for diff and HTML, and **Apache-2.0 (with its NOTICE) for Dockerfile**.
- **Verified 2026-11-14** in `tm-grammars` 1.32.22 (the `license` and `source` of each grammar). Also verified in vscode's `cgmanifest.json` files at the commit it names, and in the upstream `LICENSE` files.
- **YAML and TOML are not bundled.** Their grammars (textmate/yaml.tmbundle, textmate/toml.tmbundle) have no licence in `tm-grammars`, and none could be read upstream. They stay plain text until one is verified
