# What is kept, what is dropped

**Elements** in `ELEMENTS`. Shapes, text, gradients, patterns, clipping and masks, markers, filter primitives that load nothing, `style`, `use`. Anything else is dropped with its whole subtree. `script`, `foreignObject`, `iframe`, `a`, `image`, `feImage`, the animation elements (`animate` or `set` can write an `href` that `javascript:` fills), every prefixed element (another namespace). Any other name. Names are case sensitive. `<SCRIPT>` is not on the list.

**Attributes** in `ATTRIBUTES`: geometry, presentation, gradient and filter parameters. No `on*` attribute is on it.

- `href` and `xlink:href` stay only on `use`, the gradients, `pattern`, `textPath` and `filter`. Only when the value (after entities are read, so `&#106;avascript:` is no way round) starts with `#`. A `use` with no such reference is dropped.
- A `style` attribute is dropped when it holds `url(`, `@import`, `expression(`, `javascript:`, `behavior` or `-moz-binding`, after comments are removed. It is also dropped for a backslash, since a CSS escape can spell any of them.
- Any other attribute whose value has `url(` keeps it only for `url(#id)` of the same document.
- `xmlns` and `xmlns:xlink` stay only with their own namespaces. An attribute naming an entity the document does not define (there is no DOCTYPE) is dropped.

Text and never-kept: [text](text.md).
