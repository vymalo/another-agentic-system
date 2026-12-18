# A2A extension: UI catalog (v1): 4. In the log (16 of 16)

[All parts](../4-in-the-log.md)

**Only the operations from the last `createSurface` of the surface are read** and counted against the size ([a surface sent again](../a-surface-sent-again/1-the-catalog-continued.md#a-surface-sent-again), rule 2). Custom components are lowered to `vymalo.Choices`, `vymalo.Cards`, `vymalo.Mermaid`, `vymalo.Image` and the 19 components of version 6 (`vymalo.Code` and the rest) so the converter keeps them.

3. **Ours, but the component is not known here** (a component, not a member: an unknown `type` of a `Choices` question is rule 6, `schema`, whatever the thread's version). When the thread's version is higher than the web's, the part is
   shown as a visible placeholder, "This part of the answer needs a newer version of the app", with a reload button.
   It is refused visibly, rule 4 of ADR 0013, not dropped. Otherwise the surface is refused with the rule `catalog`.

4. **A basic catalog id.** Today's vocabulary rules hold, and our custom components are refused there.

5. **Any other `catalogId`.** Refused, rule `catalog`: "names a catalog this app does not have".

6. **A schema violation** is refused, rule `schema`; the reason names the component's id and the first error path.

The refusal shows the reason and the raw operations, as ADR 0013 already does.
