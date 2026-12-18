# A2A extension: UI catalog (v1): 1. The catalog (5 of 13)

[All parts](../1-the-catalog.md)

### Version 3 (slice 4): version 2 plus Cards and Mermaid

Two output components: nothing is sent back from either. A **card's link** is drawn as a link to a new tab and a
card never loads anything (no image, no favicon: ADR 0013 rule 5). A **Mermaid** graph is drawn by the web as an
**image** (mermaid in the browser, strict security level, no HTML labels, the SVG shown through an `<img>`), with the
source one click away as its text alternative; a graph that does not parse says so and shows its source, and does not
refuse the surface. Both are in the [web's README](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#cards-and-mermaid).

The JSON is in [`version-3-slice-4-version-2-plus-cards-a.json`](../../examples/ui-catalog/v1/version-3-slice-4-version-2-plus-cards-a.json).
