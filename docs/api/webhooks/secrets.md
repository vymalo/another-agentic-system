# Webhooks: secrets

A route is mounted only when its name is in `ORCH_SURFACES`, and its secret variable is then required: `WEBHOOK_GITHUB_SECRETS` or `WEBHOOK_GENERIC_SECRETS`. Up to two comma-separated secrets (rotation); a signature matching either is accepted. A missing, a third or a short one (under 32 bytes, `openssl rand -hex 32`) is exit 78. Secrets are never logged.
