# Projects (v1): The fields of a project: Clean-up

Part 9 of [Projects (v1): The fields of a project](the-fields-of-a-project.md).

### Clean-up

`cleanup` is `{staleDays, mode}`. A worktree is **stale** when its pull request is merged or closed, **or its chat has been idle for `staleDays`
days** (`STALE_DAYS` = 7, the owner's, row 20; the first half is the plan's reading and is *unverified* as a rule of any agent). `mode` is `ask`
(**the default: ask the person first**, the owner's, row 20) or `auto` (**clean automatically when clean**: offered as a setting, the owner's, row 20;
that it is off by default is *proposed*). `staleDays` is an integer in `MIN_STALE_DAYS` to `MAX_STALE_DAYS` (a whole `7.0` is accepted, as in
[`prompts-v1.md`](../prompts-v1/the-variables.md#the-variables)). A worktree with uncommitted or unpushed work is **never removed silently**, whatever the mode. These
are the project's **policy**; the routes that list and clean worktrees are not in v1 ([Limitations](errors-and-which-wins-7.md#limitations-what-this-is-not)).

Next: [The home](the-fields-of-a-project-10.md).
