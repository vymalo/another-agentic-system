# Token ring

Part of [Chat surface: design brief](../DESIGN.md).

*Added 2026-10-09 ([ADR 0056](../../docs/architecture/09-architecture-decisions.md)).* The owner asked for "a token gauge
(LibreChat-like ring)": how full the model's context is while an agent works, and what a thread spent, with what each sub-agent
spent counted apart. LibreChat puts its ring by the input, where the next call's context is written; so do we.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../e2e/__screens__/mobile-dark-usage-ring.png">
  <img src="../e2e/__screens__/mobile-light-usage-ring.png" alt="A finished thread on a phone. Beside the round Send button, a small ring filled about four fifths in amber; above it the Token usage popover: the agent's last call filled 82 % of the context, then the thread's tokens by model and by who spent them, Adam, the sub-agent Researcher and the asked agent Reviewer." width="320">
</picture>

Continued: [token-ring-2](token-ring-2.md).
