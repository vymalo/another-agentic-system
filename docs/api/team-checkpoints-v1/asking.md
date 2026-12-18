# Asking for a checkpoint

Three things ask for one. Each writes one `team_checkpoint` event, `{member, reason, checkpoint}`.

- **The `checkpoint` tool.** A running member calls `checkpoint(reason)`. It is written at once under the key `team-checkpoint:<member>:<message id>`, so the same call twice is one checkpoint. The turn goes on, and its end blocks the thread.
- **The last line of an answer.** A completed turn whose last non-blank line is `[checkpoint: <reason>]` writes the event after `turn_finished`. A second `[` or `]` in the line, or a blank reason, asks for nothing. A turn that called the tool writes no second one.
- **The preset's rule "pause after `<member>`".** A completed turn of that member writes one, by the system, with the reason `paused after <member>`. The rule travels in `team_formed.checkpoints` (`{after, beforePullRequest}`). "Pause before a pull request" has no caller yet.

The reason is the member's text, cut at 512 bytes on a character boundary. It is **untrusted**: show it as plain text, never as markup, a link or something to run.
