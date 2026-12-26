-- Where agents may keep what they learn with a person (docs/api/memory-v1/learning.md): when coding, with the cloud
-- agents people made, and in other chats. A person with no row has the defaults, which are the code's and not this table's.
-- An older process neither reads nor writes it.
--
-- Never edit an applied migration; add a new one.

CREATE TABLE user_memory_learning (
    owner   text    NOT NULL CHECK (owner <> ''),
    coding  boolean NOT NULL,
    agents  boolean NOT NULL,
    chats   boolean NOT NULL,
    CONSTRAINT user_memory_learning_pk PRIMARY KEY (owner)
);
