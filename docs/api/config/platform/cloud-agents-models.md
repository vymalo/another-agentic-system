# Every key: cloudAgents models, skills and limits

| Key | Meaning |
|---|---|
| `models` | the models a person may pick, 1 to 32, in the order the app lists them: an `id` (1 to 64 of `a-z`, `0-9`, `.`, `_`, `-`, unique), a `label` (1 to 80), and the platform's `endpoint` and `model` alias |
| `toolServers` | ids of `toolServers` a person may give their agent, at most 64; each is attached to every new thread of that agent. Absent: none |
| `skills.maxSkillBytes` | most bytes of one skill (description, text and files together): 1 KiB to 16 MiB; `262144` (256 KiB) |
| `skills.maxTotalBytes` | most bytes of all a cloud agent's skills: 1 KiB to 64 MiB, not less than `maxSkillBytes`; `8388608` (8 MiB) |
