# Admin: sign-up, blocks, profiles

Procedures; handlers unmounted; every answer `no-store`; nothing logged from bodies.

## Sign-up gate: `src/signup.rs`, `tests/signup.rs`

`createInvitation`, `listInvitations`, `revokeInvitation` (all need `admin`) and `redeemInvitation`. The token is in the answer of `createInvitation` only. Codes: `signup_disabled` 404; `signup_closed` 403 (from the gate when a person starts a run); `invitation_invalid` 403; `too_many_invitations` 409; `signup_unavailable` 503. The operator's hook adds `signup_denied` 403 and `signup_hook_unavailable` 503. With `signup.mode: verify`, `verification_required` 403 comes from the run check. See the [contract](../../../../docs/api/signup.md).

## Kill switch: `src/blocks.rs`, `tests/blocks.rs`

`blockPerson`, `unblockPerson` (`POST /api/admin/blocks/lift`), `listBlocks`, all `person.block` or `admin`. The person's key is in the body, never the path. Codes: `kill_switch_disabled` 404, `already_blocked` 409, `kill_switch_unavailable` 503; `person_blocked` 403 from the run check and from account erasure. [Contract](../../../../docs/api/kill-switch.md).

`switch_block_for_service` is the same for a service ([contract](../../../../docs/api/kill-switch/service.md)). It authenticates nobody: mount it only behind `orch_credential_broker::block_router`.

## Limit profiles: `src/profiles.rs`

`assignProfile`, `unassignProfile`, `listProfileAssignments`, all `admin`, person's key in the body. Without a `limits` section each answers 404 `limits_disabled`.
