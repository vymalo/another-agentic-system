# The document's rules

The source is **unavailable, not empty**, when the body:

- is not JSON, or not an object with a `linkset` array;
- has no context object carrying the v1 `profile` link, or more than one (other versions' context objects are ignored);
- exceeds 1 MiB or 500 items.

An invalid item is skipped and the rest kept. The causes are a missing, relative or non-`http(s)` `href`, and a `service` that is not an array of one valid agent id. Others are a `title` that is not a string, and a repeated id (the first wins). Malformed `tags` (not strings, empty, over 64 characters, more than 16) are dropped whole and the item kept. Unknown members and attributes are ignored.

Two rules are this reader's own. An `href` with a user name or password is skipped (the card URL is shown to every user). A title is cut at 200 characters.

Skipped items are logged at `warn`, once per change, not on every read.
