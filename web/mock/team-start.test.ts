import { describe, expect, it } from "vitest";
import { teamOf } from "./team-start";
import type { Team } from "./teams";

const preset = {
  id: "t-aaaaaaaaaaaa",
  revision: "1",
  updatedAt: "2026-12-04T09:30:00Z",
  name: "docs-crew",
  title: "Docs crew",
  lead: "checker",
  members: [
    { name: "writer", target: { agentId: "adam" }, role: "Drafts", history: "agent-keeps" },
    { name: "checker", target: { agentId: "reviewer" }, role: "Checks" },
  ],
  charter: "",
  maxHandoffs: 8,
  handoffApproval: "ask",
  pushTokens: 24_000,
} as unknown as Team;

/*
 * The mock's start of a team (docs/api/team-dispatch-v1.md "Forming a team"): `vymalo.team` is a preset id of the caller, the
 * thread is the lead's, and `team_formed` is a copy of the preset.
 */
describe("a run that names a team", () => {
  it("asks for no team when it names none", () => {
    expect(teamOf({}, [preset])).toBeUndefined();
    expect(teamOf(undefined, [preset])).toBeUndefined();
    expect(teamOf({ "vymalo.team": null }, [preset])).toBeUndefined();
  });

  it("addresses the thread to the lead's agent and copies the preset", () => {
    const started = teamOf({ "vymalo.team": "t-aaaaaaaaaaaa" }, [preset]);
    expect(started).toMatchObject({ agentId: "reviewer" });
    expect(started && "formed" in started && started.formed).toEqual({
      lead: "checker",
      members: [
        { name: "writer", agentId: "adam", role: "Drafts", history: "agent-keeps" },
        { name: "checker", agentId: "reviewer", role: "Checks", history: "agent-keeps" },
      ],
      maxHandoffs: 8,
      handoffApproval: "ask",
    });
  });

  it("refuses a value that is not a preset id with a 400", () => {
    for (const bad of [3, "docs-crew", "t-short", {}]) {
      const out = teamOf({ "vymalo.team": bad }, [preset]);
      expect(out && "refusal" in out && out.refusal.status).toBe(400);
    }
  });

  it("refuses a preset that is not the caller's with a 404", () => {
    const out = teamOf({ "vymalo.team": "t-bbbbbbbbbbbb" }, [preset]);
    expect(out && "refusal" in out && out.refusal.status).toBe(404);
  });
});
