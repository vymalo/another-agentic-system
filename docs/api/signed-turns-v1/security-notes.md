# Signed turns: security notes

Part of [signed turns (v1)](../signed-turns-v1.md).

- The key set arrives in the same card as the listing, so it is as trustworthy as the card read. A deployment that wants more pins the turn keys, and a pinned set wins over the card. On an unknown `kid` the card is read once more, live, before refusing, because a rotation may have happened since the send. The set is never cached.
- `run` must be this task's id and `cnv` the thread's. A row signed for another run or conversation, even by the right key, is refused.
- Revocation applies at ingest and at a fork, not backwards. A stored row keeps the time of its check (ADR 0111 question 3).
- Dropping the last rows is not detected by the chain. The proposed `adam-turns/v1` statement (slice T4) covers it and is required once the card lists the URI.
- Rows hold the tool outputs `steps/v1` already shows. They are bounded and kept as the steps are, and appear nowhere a step does not.
- A person's own words are chained, not signed. The prompt signature is ADR 0087.
- What adam's ADR says it does not protect still holds. That is a tool output's content, secrets, a rollback to an earlier state adam really signed, and a stolen key until revoked.
