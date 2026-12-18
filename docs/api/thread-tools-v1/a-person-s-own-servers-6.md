# A2A extension: thread tools (v1): A person's own servers, part 6

Part 6 of [A2A extension: thread tools (v1): A person's own servers](a-person-s-own-servers.md).

- **`tools/call`.** The lease is taken again, for this one call, and **nothing is cached**: not in the relay, not between a list
  and a call. **The lease and the URL are of one revision**: the definition is read again after the lease, and if the person
  edited the server in between the lease is dropped and the whole is done once more on the new definition; if it moves again
  the call is not made ("could not be had now"). A lease shorter than 8 bytes is not lent. A `bearer` or `oauth2` lease is sent as `Authorization: Bearer <token>`; an `api_key` lease in the header the
  person named, with the value as it is; a server of the kind `none` is connected to with no credential and the broker is
  not asked. The call is **one step** as above, with `icon: "mcp-server:<u-id>"` (the web draws a person's server, which
  supplies no icon, as the glyph of a tool).

Next: [part 7](a-person-s-own-servers-7.md).
