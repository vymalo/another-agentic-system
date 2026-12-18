# Tests

`cargo test -p orch-svg-clean`.

**`tests/corpus.rs`:** 48 hostile payloads: the SVG ones of the OWASP XSS filter evasion lists and the usual XML attacks. Each is cleaned and held to the properties of every output. No marker of an attack survives. A re-read finds only listed elements and attributes and `href`s starting `#`. Cleaning again changes nothing.

- The payloads: scripts in every spelling. Handlers on every element. `foreignObject` with an iframe. Javascript links (entity-encoded, with a tab). `use` of remote and data documents. Animation writing an `href` or handler. Images. `url()` in `style` attributes and stylesheets (an import, a comment inside a keyword, a CSS escape, a binding). Remote `fill` and `filter`. Comments that close early. Processing instructions. External and expanding entities, a billion laughs. A second root. Other namespaces.
- The hostile payload goes but the drawing around it is kept. Ordinary drawings (gradients, `use`, transforms, text with entities, a stylesheet, a filter) come back byte for byte. Every non-SVG input is an error. The nesting bound. A flat drawing of 20 000 shapes.

`src/lib.rs` has one unit test.
