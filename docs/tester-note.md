# What the system keeps, and for how long (tester note)

**DRAFT for the owner**, 2026-10-17, with the chart's database backups (ADR 0041, amended that day). Not sent, not seen by testers, not read by the owner: the wording and numbers are the owner's to change. It is the statement that ADR 0040 ("the retention is stated to testers") and ADR 0043 (decision 7: backups keep a deleted thread until they expire) say the invitation makes. Facts are *verified* (date, source) or *unverified*.

## For the invitation (a sentence to adapt)

> Your conversations are stored in a database that only the people who run the system can reach, and only you can read yours in the app (unless you share a link). If you delete a conversation it is erased from the app at once. The database is also backed up, and a backup keeps what the database held for up to about 30 days: a deleted conversation can still be in a backup until it expires. Backups are used only to restore the system, by the person who runs it. For sooner erasure, ask them; they can erase it from the live database, not from a backup.

## Parts

- [The facts behind it](tester-note/facts.md)
- [What the owner decides](tester-note/decisions.md)
