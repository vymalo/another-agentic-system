-- The token buckets of the rate limiter (`RateLimiter`, ADR 0064 amendment): one row per limited key, shared by
-- every replica. The lease and renewal routes of the thread-tools surface count one bucket per agent's lease key
-- here when `links.github.leaseRateLimit.backend` is `postgres`.
--
-- A take is one statement (`INSERT ... ON CONFLICT DO UPDATE`), so two replicas that race on one key cannot both
-- take the last token. The row holds no secret and no person: the key is the limiter's own name for what is
-- limited (`lease:agent:<id>`).
--
--   key         the bucket's name, 1 to 200 characters and no control character
--   tokens      what is left, between 0 and the rate; refilled by the caller's clock at each take
--   updated_ms  the caller's instant of the last take, in milliseconds; never moves back
--   allowed     whether the last take got its token (read back by that statement)
--   expires_at  the database's clock plus two minutes at each take. A bucket nobody asked of for that long would be
--               full again, so the next take sweeps it (a few rows at a time, skipping locked ones)
--
-- Never edit an applied migration; add a new one.

CREATE TABLE rate_buckets (
    key        text             PRIMARY KEY CHECK (char_length(key) BETWEEN 1 AND 200
                                                  AND key !~ '[\u0001-\u001f\u007f-\u009f]'),
    tokens     double precision NOT NULL CHECK (tokens >= 0),
    updated_ms bigint           NOT NULL,
    allowed    boolean          NOT NULL,
    expires_at timestamptz      NOT NULL
);

CREATE INDEX rate_buckets_expires_idx ON rate_buckets (expires_at);
