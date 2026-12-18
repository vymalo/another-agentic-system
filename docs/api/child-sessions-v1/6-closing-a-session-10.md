# A2A extension: child sessions (v1): 6. Closing a session: Conformance

Part 10 of [A2A extension: child sessions (v1): 6. Closing a session](6-closing-a-session.md).

## Conformance

What a build of an agent that lists the extension is tested for:

- a card with the params
- an activated parent reports `opened`, `reported` and `closed` for a session its model starts, and its tasks carry the sessions object
- a person's `start` answers with round 1 in a new child context. Reports `opened` by the person, and a `start` with no description is `InvalidParams`
- a `start` with a `config` within the helper's limits reports it on the session's row, on a round's own object. On each event, and one outside them, with an unknown member or not an integer is `InvalidParams`
- the card's `agents[].config` lists the options that helper takes, in the two forms of section 1. A malformed one is no config at all while the helper stays offered
- an `edit` changes an idle session's config (reported as a `round` event's whole config) and a working one's at its next step. A `null` returns an option to the folder's, and a patch outside the bounds or naming an unknown option is `InvalidParams`

Next: [conformance, continued](6-closing-a-session-10b.md).
