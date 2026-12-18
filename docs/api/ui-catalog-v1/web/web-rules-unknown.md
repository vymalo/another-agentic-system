# What the web does with an unknown component or catalog

3. **Ours, but the component is not known here** (a component, not a member: an unknown `type` is `schema`, whatever the thread's version). When the thread's version is higher than the web's, the part shows the placeholder "This part of the answer needs a newer version of the app" with a reload button. It is refused visibly, not dropped (ADR 0013 rule 4). Otherwise rule `catalog`.
4. **A basic catalog id:** the basic vocabulary rules hold, and our custom components are refused there.
5. **Any other `catalogId`:** rule `catalog`, "names a catalog this app does not have".
6. **A schema violation:** rule `schema`; the reason names the component's id and the first error path.

The refusal shows the reason and the raw operations (ADR 0013).
