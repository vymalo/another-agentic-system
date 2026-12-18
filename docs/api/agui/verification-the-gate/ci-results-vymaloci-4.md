# AG-UI binding: Verification (the gate) (9 of 12)

[All parts](../verification-the-gate.md)

- **Order.** The card comes before what the report decided: `vymalo.check` (pending) → `vymalo.ci` → `vymalo.check`
  (failed or passed) → `vymalo.rework`, or the end of the run. The golden [`ci.agui.json`](../../examples/agui/ci.agui.json)
  is a job that waits for CI, is sent back by a red `ci/build` for commit `…01`, and finishes on a green one for `…02`
  (one run, two subagents, two `vymalo.ci` cards).

- **Rendering rules** (what the web does, and what another consumer should): the conclusion is shown in words first
  (with an icon; colour last), and a conclusion a renderer does not know is shown by its own name with `passed` deciding
  the colour; `name`, `branch` and `summary` are plain text, and a long summary is cut with a control to read the rest;
  the link to the run is drawn only when `url` is an absolute `http` or `https` URL, checked again by the renderer
  (`target="_blank"`, `rel="noopener noreferrer"`); a card is kept under the message id on the wire (one per report, and
  replaced only when the wire says so), never under its own idea of the id; an unknown field is ignored, and a payload without a required member draws nothing.
