# Signed requests to a tool server (v1): Time, part 7

Part 7 of [Signed requests to a tool server (v1): Time](time.md).

  The order matters and each step is safe where it stands: pin the new public key (an object signed with it is now accepted,
  and none exists yet), change the orchestrator (objects signed with the old key that are still in flight verify, because
  both are pinned), unpin the old one. A key is changed on a schedule and **at once** if it may have leaked.
- A `kid` is eight bytes, so two keys can share one in theory (about 2³² keys to find a collision). A receiver tries every pinned key
  whose `kid` matches; with two pinned keys that is a lookup, and `open_claims` does it.

Next: [What the orchestrator does when it cannot sign](time-8.md).
