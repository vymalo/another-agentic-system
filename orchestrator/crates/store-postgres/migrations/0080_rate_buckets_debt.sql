-- A bounded debt in the token buckets (`RateLimiter::charge`, `Charge::Debt`): the public sharing limiter charges a
-- request that was answered 404 more tokens than the shared bucket holds, and the bucket goes below zero for as long
-- as the debt takes to be paid. The statement keeps the tokens at or above minus the capacity; this constraint is the
-- database's own bound, minus the largest capacity a `u32` can ask for.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE rate_buckets DROP CONSTRAINT rate_buckets_tokens_check;
ALTER TABLE rate_buckets ADD CONSTRAINT rate_buckets_tokens_check CHECK (tokens >= -4294967295);
