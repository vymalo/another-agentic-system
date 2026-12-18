---
sidebarTitle: Restore the database
---

# Restore the database

Continues [Back up and restore](backup-and-restore.md); do its steps 1 to 3 first. CloudNativePG restores into a **new** cluster, never in place.

![A lost cluster is stopped, then restored by the cutover file. It becomes healthy, is handed back to the chart, and is protected by a new base backup. Reusing a server name blocks the restore.](restore-the-database/cutover.svg)

- [Try a restore beside the running cluster](restore-the-database/try.md): do this first.
- Replace a lost cluster: [steps 1 to 3](restore-the-database/replace.md), [4 and 5](restore-the-database/replace-2.md), [6 to 8](restore-the-database/hand-back.md), [9 and 10](restore-the-database/finish.md).
