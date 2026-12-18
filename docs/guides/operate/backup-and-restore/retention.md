---
sidebarTitle: "3. How long a deleted thread stays"
---

# 3. How long a deleted thread stays in the backups

Part of [Back up and restore](../backup-and-restore.md). Deleting a thread erases it from the database, its files and its link, and **the backups keep it until they expire** (ADR 0043, decision 7). With the default `28d`, a thread deleted today leaves the bucket after about **29 days**, within 30. Switching backups off does **not** erase the bucket: the sweep stops with the sidecar and the data stays until someone deletes it.

## Why 28 days is the cap

The retention is a **recovery window**, not "keep the last N backups". The plugin keeps every backup and WAL segment needed to restore to any moment in the window, including the newest base backup older than it. It deletes an obsolete backup only after the next one completes.

So a window of W days keeps data about **W+1 days**. It keeps it up to W+2 if a deletion waits for the next backup (*unverified*; the sweep runs every 30 minutes). The chart therefore accepts **at most 28 days** (`28d` or `4w`). It refuses `29d`, `30d`, `5w`, the unit `m` and 0, because a ceiling of 30 would break the sentence people are given. **A longer keep is a decision about people's threads, not a value.**

The draft that tells testers "within about 30 days" is [the tester note](https://github.com/vymalo/another-agentic-system/blob/main/docs/tester-note.md).
