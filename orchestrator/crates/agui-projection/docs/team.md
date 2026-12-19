# Team events (ADR 0074)

**Hand-offs** (`handoff_proposed`, `handoff_decided`). A waiting hand-off is a `vymalo.handoff` activity (`ACTIVITY_HANDOFF`, `handoff-<n>`, `replace: true`, `state: "pending"`) and a pending interrupt with reason `handoff` (`INTERRUPT_HANDOFF`). The interrupt has no response schema, and its message is the core's words, never the note. An answer repeats the card with how it ended and takes the interrupt away. For "uses 1 of 6", the card says `used`: the hand-offs the person's last message has used, this one counted. It is the ledger's count, and a redirect moves it. A log written before it says none. A person's message ends a waiting hand-off: the card says `superseded`. Test: `tests/team_handoff.rs`.

**Checkpoints** (`team_checkpoint`). A waiting one is a `vymalo.checkpoint` activity (`ACTIVITY_CHECKPOINT`, `checkpoint-<n>`, `replace: true`, `state: "pending"`). It is also a pending interrupt with reason `checkpoint` (`INTERRUPT_CHECKPOINT`). The interrupt has no schema, and its words are the core's, never the reason. The person's answer says the card again as `continued`. A later checkpoint, a hand-off or a person's message says it `superseded`. Test: `tests/team_checkpoint.rs`.

Members: [roster and settling text](team-members.md).
