# CI cards: order and rendering

- **Order.** `vymalo.check` (pending) → `vymalo.ci` → `vymalo.check` (failed or passed) → `vymalo.rework` or the end of the run.
- **Rendering** (web, and another consumer should): the conclusion in words first, with an icon, colour last. An unknown conclusion shows by its own name, and `passed` decides colour. A long summary is cut with a control. The link is drawn only for an absolute `http(s)` `url`, checked again, with `target="_blank"` and `rel="noopener noreferrer"`. The card is kept under the wire's message id. An unknown field is ignored. A payload without a required member draws nothing.
