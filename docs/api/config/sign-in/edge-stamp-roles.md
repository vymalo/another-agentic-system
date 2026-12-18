# The edge's stamp: roles and signing clients

- **Roles.** The edge stamps none yet, so every verified person has `auth.defaultRole` and nothing more. That role never holds `admin` (the file is refused when it does). The orchestrator already reads `x-edge-roles`, a comma-separated list: when the edge stamps it, those roles replace the default. A list that cannot be read in full is 401. A role the file does not name grants nothing, so the default applies.
- **Signing clients.** `x-edge-kind` (`phone`, `desktop`, `web`) is the client of the request, so `auth.signingClients: [phone, desktop]` asks those clients for a signed prompt. A stamp with no usable kind counts as a signing client's.
