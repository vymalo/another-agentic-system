# The sign-up gate in the application

This page is part of the [`orch-app` README](README.md).

## What it does

`AppConfig.signup` (`SignupSettings`, `src/app/signup.rs`) is `None` by default: no store is read and no answer changes. Set, `check_signup` runs next to the token-allowance check, where a thread is created, a message is sent or a fork starts. A person who holds no `admin` and was not admitted by a redeemed, un-revoked invitation gets 403 `signup_closed`; a store that cannot answer is 503 (fail closed). `create_invitation`, `list_invitations` and `revoke_invitation` need `admin`. `redeem_invitation` compares the token's digest in constant time and admits only the person whose key is the invitation's address. [The contract](../../../docs/api/signup.md) has the rest.
