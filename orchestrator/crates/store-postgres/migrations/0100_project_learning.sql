-- Whether runs in the chats everyone reads may add to a shared project's memory (ADR 0139). On for every project that
-- exists, and for one an older process creates: the default keeps today's behaviour.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE projects ADD COLUMN learning boolean NOT NULL DEFAULT TRUE;
