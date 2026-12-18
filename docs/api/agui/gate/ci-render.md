# CI cards: order and rendering

- **Order.** `vymalo.check` (pending) → `vymalo.ci` → `vymalo.check` (failed or passed) → `vymalo.rework` or the end of the run.
- **Rendering** (web, and another consumer should): the conclusion in words first, with an icon, colour last; an unknown conclusion by its own name, `passed` deciding colour; a long summary cut with a control; the link drawn only for an absolute `http(s)` `url`, checked again, with `target="_blank"` and `rel="noopener noreferrer"`; the card kept under the wire's message id; an unknown field ignored; a payload without a required member draws nothing.
