import { describe, expect, it } from "vitest";
import type { TeamsLimits } from "@/features/chat/hooks/use-ui-config";
import type { ApiTeam } from "@/lib/api/types";
import {
  blankTeam,
  buildInput,
  failureOf,
  fieldsOf,
  freeName,
  parseAt,
  withoutMember,
} from "./editor";

const LIMITS: TeamsLimits = {
  limit: 50,
  minMembers: 2,
  maxMembers: 8,
  maxCharterBytes: 4096,
  minMaxHandoffs: 6,
  maxMaxHandoffs: 20,
  defaultMaxHandoffs: 6,
  minPushTokens: 4000,
  maxPushTokens: 100000,
  defaultPushTokens: 24000,
};
const CTX = { ...LIMITS, name: "crew" };

const team: ApiTeam = {
  id: "t-abcdefghijkl",
  revision: "7",
  updatedAt: "2026-12-05T10:00:00Z",
  name: "crew",
  title: "Review crew",
  lead: "boss",
  members: [
    { name: "boss", target: { agentId: "chat" }, role: "Leads." },
    {
      name: "coder",
      target: { agentId: "coder", release: "stable" },
      role: "",
      history: "orchestrator-sends",
    },
  ],
  charter: "Be kind.",
  maxHandoffs: 8,
  handoffApproval: { after: { seconds: 45 } },
  checkpoints: { after: ["coder", "ghost"], beforePullRequest: true },
  pushTokens: 30000,
  summary: true,
};

describe("blankTeam", () => {
  it("starts with the minimum members, the first as lead, and the deployment's defaults", () => {
    const f = blankTeam(LIMITS);
    expect(f.members).toHaveLength(2);
    expect(f.lead).toBe(f.members[0]?.key);
    expect([f.maxHandoffs, f.pushTokens, f.approval]).toEqual(["6", "24000", "ask"]);
  });
});

describe("fieldsOf and buildInput", () => {
  it("round-trips a saved preset, dropping a pause rule that names nobody", () => {
    const built = buildInput(fieldsOf(team));
    expect(built).toEqual({
      ok: true,
      input: {
        name: "crew",
        title: "Review crew",
        lead: "boss",
        members: [
          { name: "boss", target: { agentId: "chat" }, role: "Leads.", history: "agent-keeps" },
          {
            name: "coder",
            target: { agentId: "coder", release: "stable" },
            role: "",
            history: "orchestrator-sends",
          },
        ],
        charter: "Be kind.",
        maxHandoffs: 8,
        handoffApproval: { after: { seconds: 45 } },
        checkpoints: { after: ["coder"], beforePullRequest: true },
        pushTokens: 30000,
        summary: true,
      },
    });
  });

  it("sends no checkpoints when there are no rules, and no release when it is empty", () => {
    const f = blankTeam(LIMITS);
    f.members[0] = { ...f.members[0], name: "a", agentId: "chat", release: "  " } as never;
    f.members[1] = { ...f.members[1], name: "b", agentId: "coder" } as never;
    const built = buildInput(f);
    expect(built.ok && built.input.checkpoints).toBeFalsy();
    expect(built.ok && built.input.members[0]?.target).toEqual({ agentId: "chat" });
    expect(built.ok && built.input.handoffApproval).toBe("ask");
  });

  it("follows a renamed member in the lead and the pause rules", () => {
    const f = fieldsOf(team);
    const coder = f.members[1];
    if (!coder) throw new Error("no member");
    coder.name = "builder";
    const built = buildInput({ ...f, lead: coder.key });
    expect(built.ok && built.input.lead).toBe("builder");
    expect(built.ok && built.input.checkpoints?.after).toEqual(["builder"]);
  });

  it("says a number field that is not a whole number before sending, and leaves ranges to the server", () => {
    const f = fieldsOf(team);
    const bad = buildInput({ ...f, maxHandoffs: "six" });
    expect(bad).toMatchObject({
      ok: false,
      failure: { target: { field: "maxHandoffs" } },
    });
    const zero = buildInput({ ...f, maxHandoffs: "0" });
    expect(zero.ok && zero.input.maxHandoffs).toBe(0);
    expect(buildInput({ ...f, pushTokens: "" })).toMatchObject({
      ok: false,
      failure: { target: { field: "pushTokens" } },
    });
    expect(buildInput({ ...f, afterSeconds: "1.5" })).toMatchObject({
      ok: false,
      failure: { target: { field: "handoffApproval" } },
    });
  });

  it("reads an approval it does not understand as ask", () => {
    expect(fieldsOf({ ...team, handoffApproval: { weird: 1 } }).approval).toBe("ask");
    expect(fieldsOf({ ...team, handoffApproval: "auto" }).approval).toBe("auto");
  });
});

describe("withoutMember", () => {
  it("moves the lead to the first member and drops the pause rule of the member removed", () => {
    const f = fieldsOf(team);
    const [boss, coder] = f.members;
    if (!boss || !coder) throw new Error("no members");
    const out = withoutMember({ ...f, pauseAfter: [coder.key] }, boss.key);
    expect(out.members.map((m) => m.name)).toEqual(["coder"]);
    expect(out.lead).toBe(coder.key);
    expect(withoutMember({ ...f, pauseAfter: [coder.key] }, coder.key).pauseAfter).toEqual([]);
  });
});

describe("freeName", () => {
  it("keeps a free name and numbers a taken one", () => {
    expect(freeName("coder", ["boss"])).toBe("coder");
    expect(freeName("coder", ["coder", "coder-2"])).toBe("coder-3");
  });
});

describe("parseAt", () => {
  it("names the field, the member and its part", () => {
    expect(parseAt("title")).toEqual({ field: "title" });
    expect(parseAt("members")).toEqual({ field: "members" });
    expect(parseAt("members.1")).toEqual({ field: "member", index: 1, part: null });
    expect(parseAt("members.0.agentId")).toEqual({ field: "member", index: 0, part: "agentId" });
    expect(parseAt("checkpoints.after.ghost")).toEqual({ field: "checkpoints" });
    expect(parseAt("members.0.nope")).toEqual({ field: "form" });
    expect(parseAt("something")).toEqual({ field: "form" });
    expect(parseAt(undefined)).toEqual({ field: "form" });
  });
});

describe("failureOf", () => {
  it("says each rule of the preset at its field", () => {
    expect(failureOf({ status: 400, code: "bad_name", at: "name" }, CTX).target).toEqual({
      field: "name",
    });
    expect(
      failureOf({ status: 400, code: "bad_max_handoffs", at: "maxHandoffs" }, CTX).message,
    ).toBe("The most hand-offs for one message is 6 to 20.");
    expect(failureOf({ status: 400, code: "bad_push_tokens", at: "pushTokens" }, CTX).message).toBe(
      "The history budget is 4,000 to 100,000 tokens.",
    );
    expect(failureOf({ status: 400, code: "bad_charter", at: "charter" }, CTX).message).toMatch(
      /4,096 bytes/,
    );
  });

  it("puts a member's problem on the member's part, and one about the member alone on its name", () => {
    const agent = failureOf(
      { status: 422, code: "member_agent_refused", at: "members.1.agentId" },
      CTX,
    );
    expect(agent.target).toEqual({ field: "member", index: 1, part: "agentId" });
    expect(agent.message).toMatch(/^Member 2: you may not use this agent/);
    const dup = failureOf({ status: 400, code: "bad_member_name", at: "members.1.name" }, CTX);
    expect(dup.target).toEqual({ field: "member", index: 1, part: "name" });
    expect(
      failureOf({ status: 400, code: "bad_member_role", at: "members.0.role" }, CTX).message,
    ).toMatch(/^Member 1: a role is at most 280/);
  });

  it("names the name that is taken, and reads again after the limit or a stale revision", () => {
    expect(failureOf({ status: 409, code: "name_taken" }, CTX)).toMatchObject({
      message: "You already have a team named crew. Choose another name.",
      target: { field: "name" },
    });
    expect(failureOf({ status: 409, code: "too_many_teams" }, CTX)).toMatchObject({
      reread: true,
      target: { field: "form" },
    });
    expect(failureOf({ status: 409, code: "stale_revision" }, CTX)).toMatchObject({
      stale: true,
      reread: true,
    });
  });

  it("says a missing team, a lost write and a signed-out session from the status", () => {
    expect(failureOf({ status: 404 }, CTX)).toMatchObject({ gone: true, reread: true });
    expect(failureOf({ status: 503 }, CTX)).toMatchObject({ reread: true });
    expect(failureOf({ status: 0 }, CTX).message).toMatch(/may or may not/);
    expect(failureOf({ status: 401 }, CTX).message).toMatch(/Sign in again/);
    expect(failureOf({ status: 403 }, CTX).message).toMatch(/roles/);
    expect(failureOf({ status: 418 }, CTX).message).toMatch(/did not accept/);
  });
});
