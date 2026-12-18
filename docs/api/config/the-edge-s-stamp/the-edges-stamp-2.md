# The orchestrator's configuration file: The edge's stamp (2 of 4)

[All parts](../the-edge-s-stamp.md)

- **The person** is `x-edge-sub`, read as `auth.jwt.userClaim: sub` reads a token. `x-edge-verified` must be `1`, and
  `x-account-id`, when sent, must be the same value. `jwt_or_edge` therefore needs `userClaim: sub`.

- **Roles.** The role assertion is a platform record the edge has not built yet, so the edge stamps no roles today. Until it
  does, every person the edge verified has `auth.defaultRole` and nothing more. That role never holds `admin`, and the file is
  refused when it does. The orchestrator already reads `x-edge-roles`, a comma-separated list. When the edge stamps it, those
  roles replace the default. A list that cannot be read in full is a 401. A role the file does not name grants nothing, so the
  default applies. This depends on the edge's role-assertion work.

- **Signing clients.** `x-edge-kind` (`phone`, `desktop`, `web`) is the client of the request, so `auth.signingClients: [phone, desktop]`
  asks those clients for a signed prompt. A stamp with no usable kind counts as a signing client's.
