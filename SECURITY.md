# Security policy

## Report a vulnerability privately

Use GitHub's private vulnerability reporting: the repository's **Security** tab, then **Report a vulnerability**. Or open <https://github.com/vymalo/another-agentic-system/security/advisories/new>. **Do not open a public issue, pull request or discussion for a vulnerability.**

Include:

- What is affected (orchestrator, web, chart, edge, a dev script) and the commit or image tag.
- What an attacker can do, and what they need first (an account, a role, network access).
- Steps to reproduce or a proof of concept; the easiest is the offline local stack ([Test it locally](dev/README.md#test-it-locally)).
- Anything you know about a fix.

Reproduce against your own stack. Do not test a deployment you do not own, or read or change other people's data.

## Scope

The code in this repository and the chart in `deploy/`. For a weakness in a third-party component, report it to that project, and tell us if our configuration makes it worse.

## Known limitations need no report

Report these as an ordinary issue or pull request if you have a fix: the coder's [known limits](https://github.com/vymalo/another-adam-rs/blob/1b32453f42d2c7533e081e600c58c1461055b2d3/docs/decisions/0041-a-run-pod-sees-only-its-own-run.md#known-limits-not-built). The owner's open questions (private); the `security` tickets of the [roadmap](ROADMAP.md). The MVP is proven on mocks only and unaudited.

Fixes land on `main`; no older branch is maintained.
