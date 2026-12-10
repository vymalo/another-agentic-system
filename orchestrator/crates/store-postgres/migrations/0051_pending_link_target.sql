-- A pending authorization can be for a person's link to an external account as well as for one of their
-- own MCP servers (ADR 0064, decision 4): the closed second kind of key. The column `server` keeps
-- its name and gains a second form, `link:` and the provider's word (today `link:github`), so no row
-- is rewritten and the rows that exist are untouched. Only the check that read `u-` and ten
-- characters is widened.
--
-- The table stays one table: UNIQUE (owner, server) is still the rule of one pending authorization
-- per target of each person, so the table is still bounded at one row per target of each person.
-- The link of a person is completed by the signed-in client, whose authenticated route compares the
-- person this row names with the caller; the public callback of a server finds no server in a link's
-- row and treats its state as an unknown one.
--
-- NOT VALID first so the statement takes no long lock, then VALIDATE.
--
-- Never edit an applied migration; add a new one.

ALTER TABLE user_tool_oauth_pending DROP CONSTRAINT user_tool_oauth_pending_server_check;
ALTER TABLE user_tool_oauth_pending ADD CONSTRAINT user_tool_oauth_pending_server_check
    CHECK (server ~ '^(u-[a-z0-9]{10}|link:github)$') NOT VALID;
ALTER TABLE user_tool_oauth_pending VALIDATE CONSTRAINT user_tool_oauth_pending_server_check;
