import { describe, expect, it } from "vitest";
import { ACTIVITY, ACTOR_PART, activityPartName } from "./agui/vymalo";
import {
  checkLabel,
  checksPayload,
  commandOf,
  drawsPart,
  drawsStep,
  isAnswerPart,
  isStepPart,
  pullRequestOf,
  reworkLabel,
  shortRepository,
  turnCards,
} from "./steps";

const data = (activity: string, payload: unknown) => ({
  type: "data",
  name: activityPartName(activity),
  data: payload,
});

describe("which parts are steps", () => {
  it("statuses but a failure, artifacts, checks, CI, reworks, actions and the markers", () => {
    expect(isStepPart(data(ACTIVITY.status, { status: "working" }))).toBe(true);
    expect(isStepPart(data(ACTIVITY.status, { status: "failed", detail: "x" }))).toBe(false);
    expect(isStepPart(data(ACTIVITY.artifact, { name: "x" }))).toBe(true);
    expect(isStepPart(data(ACTIVITY.check, {}))).toBe(true);
    expect(isStepPart(data(ACTIVITY.ci, {}))).toBe(true);
    expect(isStepPart(data(ACTIVITY.rework, {}))).toBe(true);
    expect(isStepPart(data(ACTIVITY.action, {}))).toBe(true);
    expect(isStepPart(data(ACTIVITY.job, {}))).toBe(true);
    expect(isStepPart(data(ACTIVITY.step, {}))).toBe(true);
    expect(isStepPart({ type: "data", name: ACTOR_PART, data: {} })).toBe(true);
    // the words, an error and a surface stand on their own
    expect(isStepPart({ type: "text", text: "hello" })).toBe(false);
    expect(isStepPart(data(ACTIVITY.error, { message: "x" }))).toBe(false);
    expect(isStepPart(data(ACTIVITY.surface, { surface: "a" }))).toBe(false);
  });

  it("the statuses that come with the agent's words, and the markers, draw no line", () => {
    expect(drawsStep(data(ACTIVITY.status, { status: "completed" }))).toBe(false);
    expect(drawsStep(data(ACTIVITY.status, { status: "input_required" }))).toBe(false);
    expect(drawsStep(data(ACTIVITY.status, { status: "working" }))).toBe(true);
    expect(drawsStep(data(ACTIVITY.status, { status: "canceled" }))).toBe(true);
    expect(drawsStep(data(ACTIVITY.status, { status: "auth_required" }))).toBe(true);
    expect(drawsStep(data(ACTIVITY.job, { job: 2 }))).toBe(false);
    expect(drawsStep({ type: "data", name: ACTOR_PART, data: {} })).toBe(false);
    expect(drawsStep(data(ACTIVITY.artifact, { nope: 1 }))).toBe(false);
  });

  it("a step of steps/v1 draws a line when it validates, and nothing when it does not", () => {
    const report = { id: "T/a", kind: "tool", label: "read", state: "running", path: [] };
    expect(drawsStep(data(ACTIVITY.step, report))).toBe(true);
    expect(drawsPart(data(ACTIVITY.step, report))).toBe(true);
    expect(drawsStep(data(ACTIVITY.step, { ...report, state: "?" }))).toBe(false);
    expect(drawsPart(data(ACTIVITY.step, { id: "T/a" }))).toBe(false);
  });
});

describe("an ask (ADR 0026) is a step", () => {
  const ask = {
    ask: 1,
    agent: "coder",
    by: "main",
    depth: 1,
    text: "t",
    stepId: "ask-1",
    state: "running",
  };

  it("draws a line, in the turn, when it validates", () => {
    expect(isStepPart(data(ACTIVITY.ask, ask))).toBe(true);
    expect(drawsStep(data(ACTIVITY.ask, ask))).toBe(true);
    expect(drawsPart(data(ACTIVITY.ask, ask))).toBe(true);
    expect(drawsStep(data(ACTIVITY.ask, { ...ask, state: "?" }))).toBe(false);
    expect(drawsPart(data(ACTIVITY.ask, { agent: "coder" }))).toBe(false);
  });
});

describe("which parts draw something in a turn", () => {
  it("the agent's words, a step, a failed status, an error, a surface and a card", () => {
    expect(drawsPart({ type: "text", text: "hello" })).toBe(true);
    expect(drawsPart(data(ACTIVITY.status, { status: "working", detail: "x" }))).toBe(true);
    expect(drawsPart(data(ACTIVITY.status, { status: "failed", detail: "x" }))).toBe(true);
    expect(drawsPart(data(ACTIVITY.artifact, { name: "x" }))).toBe(true);
    expect(drawsPart(data(ACTIVITY.check, { source: "ci", attempt: 1, status: "passed" }))).toBe(
      true,
    );
    expect(drawsPart(data(ACTIVITY.error, { message: "x" }))).toBe(true);
    expect(drawsPart(data(ACTIVITY.surface, { surface: "a" }))).toBe(true);
  });

  it("a trusted request the client draws, known or not (then as words and a link)", () => {
    expect(
      drawsPart(data(ACTIVITY.trustedRequest, { component: "McpCredential", hints: {} })),
    ).toBe(true);
    expect(drawsPart(data(ACTIVITY.trustedRequest, { component: "ApiKeyCreate", hints: {} }))).toBe(
      true,
    );
    expect(drawsPart(data(ACTIVITY.trustedRequest, { hints: {} }))).toBe(false);
    expect(drawsPart(data(ACTIVITY.trustedRequest, null))).toBe(false);
  });

  it("blank words, the statuses that come with the words, the markers and unknown parts draw nothing", () => {
    expect(drawsPart({ type: "text", text: "  \n" })).toBe(false);
    expect(drawsPart({ type: "text" })).toBe(false);
    expect(drawsPart(data(ACTIVITY.status, { status: "completed" }))).toBe(false);
    expect(drawsPart(data(ACTIVITY.status, { status: "input_required" }))).toBe(false);
    expect(drawsPart({ type: "data", name: ACTOR_PART, data: {} })).toBe(false);
    expect(drawsPart(data(ACTIVITY.job, { job: 2 }))).toBe(false);
    expect(drawsPart({ type: "data", name: "agui-activity/unknown", data: {} })).toBe(false);
    expect(drawsPart({ type: "image" })).toBe(false);
  });
});

describe("an action that answers a Choices", () => {
  const action = (context: unknown) =>
    data(ACTIVITY.action, { surfaceId: "s1", name: "answer", sourceComponentId: "pick", context });

  it("is the person's answer: not a step, and no line", () => {
    const part = action({ answers: [{ id: "db", values: ["pg"] }] });
    expect(isAnswerPart(part)).toBe(true);
    expect(isStepPart(part)).toBe(false);
    expect(drawsStep(part)).toBe(false);
  });

  it("any other action stays a step: a button's context, a malformed answer, no context at all", () => {
    for (const context of [{ choice: "a" }, { answers: "x" }, { answers: [] }, undefined]) {
      const part = action(context);
      expect(isAnswerPart(part), JSON.stringify(context)).toBe(false);
      expect(isStepPart(part), JSON.stringify(context)).toBe(true);
      expect(drawsStep(part), JSON.stringify(context)).toBe(true);
    }
  });

  it("only the action activity can be one: the same shape in another activity is not read", () => {
    const body = {
      surfaceId: "s1",
      name: "answer",
      context: { answers: [{ id: "a", values: [] }] },
    };
    expect(isAnswerPart(data(ACTIVITY.status, body))).toBe(false);
    expect(isAnswerPart({ type: "text", text: "x" })).toBe(false);
  });
});

describe("the words of a step", () => {
  it("a command is a working detail written as a shell prompt", () => {
    expect(commandOf("$ cargo test -p auth")).toBe("cargo test -p auth");
    expect(commandOf("  $   git push  ")).toBe("git push");
    expect(commandOf("Reading the code")).toBeUndefined();
    expect(commandOf("$ ")).toBeUndefined();
    expect(commandOf("costs $5")).toBeUndefined();
  });

  it("a repository is owner/name without its host", () => {
    expect(shortRepository("github.com/acme/demo")).toBe("acme/demo");
    expect(shortRepository("https://github.com/acme/demo.git")).toBe("acme/demo");
    expect(shortRepository("gitlab.example.com/group/sub/project")).toBe("group/sub/project");
    expect(shortRepository("demo")).toBe("demo");
  });

  it("the agent's checks: the summary and the findings of its JSON, nothing else", () => {
    expect(
      checksPayload(JSON.stringify({ passed: false, summary: "1 failed", findings: ["a", 2] })),
    ).toEqual({ summary: "1 failed", findings: ["a"] });
    expect(checksPayload("not json")).toEqual({ findings: [] });
    expect(checksPayload(undefined)).toEqual({ findings: [] });
    expect(checksPayload("null")).toEqual({ findings: [] });
  });

  it("a check of the gate says what its source does or said", () => {
    expect(checkLabel({ source: "ci", status: "pending", stale: false })).toBe("Waiting for CI");
    expect(checkLabel({ source: "ci", status: "failed", stale: false })).toBe("CI failed");
    expect(checkLabel({ source: "verifier", status: "passed", stale: false })).toBe(
      "The verifier approved the work",
    );
    expect(checkLabel({ source: "agent_checks", status: "failed", stale: false })).toBe(
      "The agent's checks failed",
    );
    expect(checkLabel({ source: "ci", status: "failed", stale: true })).toBe("A late CI answer");
    expect(checkLabel({ source: "lint_bot", status: "pending", stale: false })).toBe(
      "Waiting for lint bot",
    );
  });

  it("a rework names what sent the agent back and the attempt that starts", () => {
    expect(
      reworkLabel({
        attempt: 2,
        maxAttempts: 3,
        findings: [{ source: "agent_checks", findings: [] }],
      }),
    ).toBe("Checks failed — trying again (2/3)");
    expect(
      reworkLabel({ attempt: 3, maxAttempts: 3, findings: [{ source: "verifier", findings: [] }] }),
    ).toBe("The review found issues — trying again (3/3)");
    expect(
      reworkLabel({ attempt: 2, maxAttempts: 5, findings: [{ source: "ci", findings: [] }] }),
    ).toBe("CI failed — trying again (2/5)");
  });
});

describe("a pull request", () => {
  it("typed by the projection: its number, repository, branch and the title of its payload", () => {
    expect(
      pullRequestOf({
        kind: "pull_request",
        name: "pull_request",
        url: "https://github.com/acme/demo/pull/12",
        number: 12,
        repository: "github.com/acme/demo",
        branch: "agent/fix",
        text: JSON.stringify({
          title: "Fix the login",
          url: "https://github.com/acme/demo/pull/12",
        }),
      }),
    ).toEqual({
      href: "https://github.com/acme/demo/pull/12",
      label: "acme/demo#12",
      number: 12,
      repository: "acme/demo",
      branch: "agent/fix",
      title: "Fix the login",
    });
  });

  it("says where its link goes, whatever the payload claims", () => {
    // the payload says acme/demo#12; the link goes to evil.example
    expect(
      pullRequestOf({
        kind: "pull_request",
        name: "pull_request",
        url: "https://evil.example/acme/demo/pull/9",
        number: 12,
        repository: "github.com/acme/demo",
      }),
    ).toEqual({
      href: "https://evil.example/acme/demo/pull/9",
      label: "evil.example/acme/demo#9",
      number: 9,
      repository: "acme/demo",
    });
    // a URL that names no repository and number is labelled by its host
    expect(
      pullRequestOf({
        kind: "pull_request",
        name: "pull_request",
        url: "https://evil.example/review",
        number: 12,
        repository: "github.com/acme/demo",
      }),
    ).toEqual({ href: "https://evil.example/review", label: "evil.example" });
    // a link a browser would send elsewhere is none
    expect(
      pullRequestOf({
        kind: "pull_request",
        name: "pull_request",
        url: "https://github.com@evil.example/acme/demo/pull/1",
      }),
    ).toBeUndefined();
  });

  it("a typed one without a usable URL is none", () => {
    expect(pullRequestOf({ kind: "pull_request", name: "pull_request" })).toBeUndefined();
  });

  it("a file whose link is a pull request URL, with the file's text as a note", () => {
    expect(
      pullRequestOf({
        kind: "file",
        name: "result",
        uri: "https://github.com/acme/demo/pull/1",
        text: "echo: hi",
      }),
    ).toEqual({
      href: "https://github.com/acme/demo/pull/1",
      label: "acme/demo#1",
      number: 1,
      repository: "acme/demo",
      note: "echo: hi",
    });
    expect(pullRequestOf({ kind: "file", name: "notes", uri: "https://example.com/a" })).toBe(
      undefined,
    );
  });
});

describe("the cards of a turn", () => {
  const pr = (number: number, title: string) => ({
    kind: "pull_request" as const,
    name: "pull_request",
    url: `https://github.com/acme/demo/pull/${number}`,
    text: JSON.stringify({ title }),
  });

  it("a pull request reported again by a later attempt is one card, the last report", () => {
    const cards = turnCards([
      pr(12, "first try"),
      { kind: "branch", name: "branch" },
      { kind: "file", name: "notes", text: "a" },
      pr(12, "second try"),
      pr(13, "another"),
      { kind: "file", name: "notes", text: "b" },
    ]);
    expect(
      cards.map((c) => ("pr" in c ? `pr:${c.pr.label}:${c.pr.title}` : `file:${c.file.text}`)),
    ).toEqual(["file:a", "pr:acme/demo#12:second try", "pr:acme/demo#13:another", "file:b"]);
  });

  it("a file is the same card again only when it links to the same place", () => {
    const file = (uri: string) => ({ kind: "file" as const, name: "report", uri });
    expect(turnCards([file("https://example.com/a"), file("https://example.com/a")])).toHaveLength(
      1,
    );
    expect(turnCards([file("https://example.com/a"), file("https://example.com/b")])).toHaveLength(
      2,
    );
  });

  it("a file the store kept is one card per hash, whatever it was called", () => {
    const sha = (c: string) => c.repeat(64);
    const kept = (c: string, filename: string) => ({
      kind: "file" as const,
      name: "chart",
      href: `/api/threads/t-1/artifacts/${sha(c)}`,
      sha256: sha(c),
      size: 70,
      filename,
      preview: "image" as const,
    });
    const cards = turnCards([kept("a", "one.png"), kept("a", "again.png"), kept("b", "two.png")]);
    expect(cards.map((c) => ("file" in c ? c.file.filename : "pr"))).toEqual([
      "again.png",
      "two.png",
    ]);
  });
});

describe("the card of a subagent (child-sessions/v1)", () => {
  const session = {
    session: "s1",
    agent: "planner",
    description: "plan",
    keepOpen: false,
    state: "working",
  };
  it("draws a part only in its home run, and counts as no part elsewhere", () => {
    expect(drawsPart(data(ACTIVITY.session, { ...session, home: true }))).toBe(true);
    expect(drawsPart(data(ACTIVITY.session, { ...session, home: false }))).toBe(false);
    expect(drawsPart(data(ACTIVITY.session, session))).toBe(false);
    expect(drawsPart(data(ACTIVITY.session, { home: true, state: "weird" }))).toBe(false);
  });
  it("is no step, so the panel's tree does not list it", () => {
    expect(isStepPart(data(ACTIVITY.session, { ...session, home: true }))).toBe(false);
  });
  it("leaves the start line to the line above the turn", () => {
    expect(drawsPart(data(ACTIVITY.sessionStart, { home: true }))).toBe(false);
  });
});

describe("a team's hand-off and checkpoint cards (ADR 0074)", () => {
  const handoff = { proposal: 1, from: "lead", to: ["a"], state: "pending" };
  const checkpoint = { checkpoint: 1, member: "lead", reason: "look", state: "pending" };

  it("draws in the run that first said it and in no other", () => {
    expect(drawsPart(data("vymalo.handoff", { ...handoff, home: true }))).toBe(true);
    expect(drawsPart(data("vymalo.handoff", { ...handoff, home: false }))).toBe(false);
    expect(drawsPart(data("vymalo.handoff", handoff))).toBe(false);
    expect(drawsPart(data("vymalo.checkpoint", { ...checkpoint, home: true }))).toBe(true);
    expect(drawsPart(data("vymalo.checkpoint", { ...checkpoint, home: false }))).toBe(false);
  });

  it("draws nothing for a card of a bad shape, and is no step of the panel's tree", () => {
    expect(drawsPart(data("vymalo.handoff", { ...handoff, home: true, state: "weird" }))).toBe(
      false,
    );
    expect(drawsPart(data("vymalo.checkpoint", { home: true }))).toBe(false);
    expect(isStepPart(data("vymalo.handoff", { ...handoff, home: true }))).toBe(false);
  });
});
