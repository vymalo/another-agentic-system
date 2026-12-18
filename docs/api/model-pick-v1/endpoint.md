# Model pick (v1): the card's `endpoint`

Part of [A2A extension: model pick (v1)](../model-pick-v1.md).

`endpoint` is optional: the deployment's label for the model endpoint the alias maps to, the key of `models.endpoints.<name>`, never a provider, host, URL or key. At run start the orchestrator resolves the person's pick (or the card's `default`) against the **live** card. It records that `endpoint` on the run's binding ([ADR 0084](../../architecture/09-architecture-decisions.md)). A card naming none leaves the binding with no endpoint, and the credential lookup answers `unavailable` (fail closed). A later message of a run bound to one endpoint that picks another alias is refused (`409`), never re-pointed.
