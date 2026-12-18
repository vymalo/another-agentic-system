# Tests

Run `cargo test -p orch-svg-clean`.

`tests/corpus.rs` cleans 48 hostile payloads, from the OWASP XSS filter evasion lists and the usual XML attacks. It holds every output to three properties:

- No marker of an attack survives.
- A re-read finds only listed elements, listed attributes and `href`s that start with `#`.
- Cleaning the output again changes nothing.

The payloads cover scripts, event handlers, `foreignObject` with an iframe and javascript links. They also cover `use` of remote documents, animation that writes an `href`, images and `url()` in styles. The rest are external and expanding entities, a second root and other namespaces.

The same file checks that the drawing around a hostile payload survives and that ordinary drawings come back byte for byte. It checks that every non-SVG input is an error, the nesting bound, and a flat drawing of 20 000 shapes. `src/lib.rs` has one unit test.
