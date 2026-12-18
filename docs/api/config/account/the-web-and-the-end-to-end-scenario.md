# The orchestrator's configuration file: account (7 of 7)

[All parts](../account.md)

#### The web and the end-to-end scenario

The web offers **Delete my account** in the account menu, only to a person whose roles hold `account.delete`, as `getMe` lists it. The dialog says that the erase cannot be undone and asks the person to type their key again. It shows `confirmation_mismatch` and `account_busy` in words. When the erase goes through, it lists what was erased and what was not, shows `identityNote`, and signs the person out. The key is shown only to the person who owns it, and nothing the person typed outlives the dialog.

`dev/account-e2e.sh` runs the whole erase against the stack on its mocks. It checks the volume, the database, the other person's data, the refusals and the log. The stack has no GitHub authorisation server, so the revoke of the link is covered by the tests of `orchestrator/crates/app/tests/account.rs` and not by that script.

A person's memory notes and grants ([memory](../../memory-v1.md)) are erased with the account, when the deployment keeps memory (`memory` is configured). The other person's notes are never touched.
