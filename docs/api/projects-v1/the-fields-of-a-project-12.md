# Projects (v1): The fields of a project, part 12

Part 12 of [Projects (v1): The fields of a project](the-fields-of-a-project.md).

1. **The model server:** the **chat's**, then the **project's**, then the **agent's** (the owner's, row 26). The project's layer is its list's
   **first** id (*proposed*; see [Open](../../architecture/09-architecture-decisions.md)). A chat with no project has no project layer.
   This chooses a *server*. A model **alias** a person picks ([`model-pick-v1.md`](../model-pick-v1.md)) is a different choice, the agent's.
2. **The instructions:** the project's `instructions` are read **first**, then each repository's own `AGENTS.md` (else `CLAUDE.md`), in the
   project's order of repositories. The project's text grants no tool and no tier, as a repository's file does not ([adam-rs ADR 0044](https://github.com/vymalo/another-adam-rs/blob/1b32453f42d2c7533e081e600c58c1461055b2d3/docs/decisions/0044-paged-tools-a-stable-prompt-prefix-a-plan-skills-commands-and-project-context.md),
   decision 10: *unverified* here, not re-read on 2026-11-24). **How the text reaches the agent** (A2A metadata or the agent's folder) is *unverified* and
   [Open](../../architecture/09-architecture-decisions.md).

Next: [part 13](the-fields-of-a-project-13.md).
