# A2A extension: UI catalog (v1): 4. In the log (10 of 16)

[All parts](../4-in-the-log.md)

| Member | Value |
|---|---|
| `components` | `{Choices: <the thread's Choices schema>}` and nothing else. From [version 8](../version-8-a-question-that-shows-what-it-asks/version-8-a-question-that-shows-what-it-asks.md#a-question-shows) the schema is the thread's **without `show`**: the member is taken out of the question's properties and the sentence of the component's description that offers it is cut (a `Choices` with no `show`, versions 1 to 7, is sent unchanged), because the components `show` may name are not in this catalog and nobody sees an asked agent's surface. A form of an asked agent that names `show` anyway is not read by the orchestrator, which only notes that the agent showed a surface: the surface is not drawn, the ask ends with `form` like any form, its task is cancelled (`cancel_form`) and the ledger refuses a further ask of that agent in the job (`AskRefusal::FormPending`) ([ADR 0026](../../../architecture/09-architecture-decisions.md)) |
| `digest` | recomputed over the canonical JSON of the derived catalog, exactly as [section 2](../the-plan/2-digest-version-and-the-lock.md#2-digest-version-and-the-lock) says; it is never the thread's digest, and nothing compares the two |
