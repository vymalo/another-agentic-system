# Open a pull request

Part of [Contributing](../CONTRIBUTING.md).

1. Branch, and open a pull request against `main`, one concern each.
2. Give it a Conventional Commit title.
3. Fill in [`.github/PULL_REQUEST_TEMPLATE.md`](../.github/PULL_REQUEST_TEMPLATE.md), the AI-governance template. Its sections are Summary (linking the source of truth, such as the issue), Intent, Scope and Verification. The rest are Screenshots or evidence, Risk, AI Usage Declaration and Reviewer Focus. Verification holds the commands you ran and their results. The `AI Governance` check fails if the body is missing them.
4. `AI Governance`, `Commit Lint`, `Docs` and the workflows for the paths you changed must pass.
5. A maintainer merges when CI is green.

## AI-assisted contributions

Welcome. Declare in the *AI Usage Declaration* what the AI did, and that you read, understand and accept responsibility for every change, generated tests included. AI output is not evidence: run the checks yourself. The rules are in the [AI governance](https://adorsys-gis.github.io/ai-governance/) guide. Point a coding agent at [`CLAUDE.md`](../CLAUDE.md) (`AGENTS.md` links to it).
