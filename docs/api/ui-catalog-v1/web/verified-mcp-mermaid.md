# What was verified: MCP, Mermaid, and what was not

- MCP: a tool may return `structuredContent` and should also return the same JSON as text. A protocol error such as an unknown tool is a JSON-RPC error (`-32602`). A tool's own failure is a result with `isError: true` (MCP 2025-11-25).
- Mermaid (`mermaid` 12.0.0, MIT, run in the installed package; see the [web README](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#dependencies-and-patches)). `securityLevel` and `maxTextSize` are in mermaid's default `secure` list. So a directive or front matter cannot change them. `htmlLabels` and `theme` are not, so the web adds them, with the CSS, font, look and layout. Ten graph kinds (flowchart, sequence, class, state, entity relationship, Gantt, pie, mind map, timeline, git graph) are drawn in Chromium as an image.

*Unverified:* that every adam-rs agent read an inline catalog under both capability keys. How the lowered custom components behave in the installed `@assistant-ui` packages. The 64 KiB limit against the real catalog's size.
