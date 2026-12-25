# The sign-up gate in the application

This page is part of the [`orch-app` README](README.md).

## What it does

`AppConfig.signup` (`SignupSettings`, `src/app/signup.rs`) is `None` by default: no store is read and no answer changes. Set, `check_signup` runs next to the token-allowance check, where a thread is created, a message is sent or a fork starts. A person gets 403 `signup_closed` unless they hold `admin` or redeemed an invitation that stands. A store that cannot answer is 503 (fail closed). `create_invitation`, `list_invitations` and `revoke_invitation` need `admin`. `redeem_invitation` compares the token's digest in constant time and admits only the person whose key is the invitation's address. [The contract](../../../docs/api/signup.md) has the rest.

## The proof before a first run

`AppConfig.proof` (`ProofSettings`, `src/app/proof.rs`) is `signup.mode: verify`. `None` by default, and never set together with `signup`.

- `check_own_agent_proof` runs before the person's own agent is made or woken.
- `check_sandbox` reads the card and asks for any other agent that needs a proof.
- While the person is not proven, the job keeps `Job.unproven`. The dispatcher calls `check_started_agent` for asked agents, team members and the verifier, and asks the hook itself.

An allow goes to the store (`SignupProofs`), and `erase_account` deletes it. Tests: `tests/proof.rs`. [The contract](../../../docs/api/signup/verify.md).
