# Tests

`cargo test -p orch-svg-clean`.

**`tests/corpus.rs`:** 48 hostile payloads (the SVG ones of the OWASP XSS filter evasion lists and the usual XML attacks), each cleaned and held to the properties of every output: no marker of an attack survives; a re-read finds only listed elements and attributes and `href`s starting `#`; cleaning again changes nothing.

- The payloads: scripts in every spelling; handlers on every element; `foreignObject` with an iframe; javascript links (entity-encoded, with a tab); `use` of remote and data documents; animation writing an `href` or handler; images; `url()` in `style` attributes and stylesheets (an import, a comment inside a keyword, a CSS escape, a binding); remote `fill` and `filter`; comments that close early; processing instructions; external and expanding entities, a billion laughs; a second root; other namespaces.
- The hostile payload goes but the drawing around it is kept; ordinary drawings (gradients, `use`, transforms, text with entities, a stylesheet, a filter) come back byte for byte; every non-SVG input is an error; the nesting bound; a flat drawing of 20 000 shapes.

`src/lib.rs` has one unit test.
