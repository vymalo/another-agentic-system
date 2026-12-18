# The mock server of the team pages

`web/mock/teams.ts` holds the same rules as the orchestrator and serves `teams` in `getConfig`. A test sets it with `POST /__mock/teams`. `web/e2e/team.spec.ts` runs the page against it.

`POST /__mock/team-thread` seeds a team thread with a hand-off or a checkpoint that waits. The mock applies `decideHandoff` and `decideCheckpoint` to its log as the orchestrator does. A run that carries `vymalo.team` forms the team from the preset (`web/mock/team-start.ts`). `web/e2e/team-cards.spec.ts` runs the cards and the picker against it.
