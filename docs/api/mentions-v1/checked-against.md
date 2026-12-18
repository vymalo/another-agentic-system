# Mentions: checked against

Part of [mentions (v1)](../mentions-v1.md).

JavaScript's `length` and the LSP default both count UTF-16 code units (`"😄".length` is 2).

Not yet checked: that `selectionStart` and `Intl.Segmenter` indices count UTF-16 units (the composer test with an emoji before the mention checks it). Also not checked: that every adam-rs agent reads the metadata.
