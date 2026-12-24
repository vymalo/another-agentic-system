# Signed turns: conformance

Part of [signed turns (v1)](../signed-turns-v1.md). Follows [what the build changes](what-the-build-changes.md).

## Conformance

Not built (card ANR-914, after adam's ANR-910 and a pin bump): `dev/signed-turns-real-e2e.sh`, in `cargo xtask dev e2e-all`. With the real adam image and a turn key from the stack:

1. The card lists the extension and its key set.
2. A task's rows verify against the card's key set.
3. A row altered in transit (a proxy flips one byte of a tool result) is refused and logged with its reason. The message and step are marked `unverified` while the text still arrives. A message whose text was altered but whose rows are intact is `unverified` too.
4. A fork sends the rows back and the new run's rows verify under the new run.
5. An agent that does not list the URI is plain A2A: nothing activated, nothing stored.

[Mock-agent checks and what was verified](checked-against.md).
