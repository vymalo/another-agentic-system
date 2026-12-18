import { describe, expect, it } from "vitest";
import {
  inputCut,
  parseAction,
  parseActor,
  parseAnswers,
  parseArtifact,
  parseAsk,
  parseCheck,
  parseCi,
  parseError,
  parseJob,
  parseLimit,
  parseRework,
  parseStatus,
  parseStep,
  parseSuggestions,
  parseToolIds,
  parseTools,
  parseTrustedRequest,
  parseUiCatalog,
  serverOfIcon,
} from "./vymalo";

describe("reading an activity's content", () => {
  it("keeps what is known and drops what is not", () => {
    expect(
      parseStatus({
        status: "input_required",
        detail: "Which branch?",
        actor: { type: "agent", name: "coder", revision: "coder-r47", extra: 1 },
        other: true,
      }),
    ).toEqual({
      status: "input_required",
      detail: "Which branch?",
      actor: { type: "agent", name: "coder", revision: "coder-r47" },
    });
    expect(parseStatus({ status: "working" })).toEqual({ status: "working" });
  });

  it("refuses a shape it does not know: nothing is drawn, nothing is guessed", () => {
    expect(parseStatus({ status: "exploding" })).toBeNull();
    expect(parseStatus("working")).toBeNull();
    expect(parseStatus(null)).toBeNull();
    expect(parseArtifact({ text: "no name" })).toBeNull();
    expect(parseArtifact([])).toBeNull();
    expect(parseError({ retryable: true })).toBeNull();
    expect(parseAction({ surfaceId: "s" })).toBeNull();
    expect(parseActor({ type: "robot", name: "x" })).toBeUndefined();
    expect(parseActor({ type: "user" })).toBeUndefined();
  });

  it("artifacts and errors", () => {
    expect(
      parseArtifact({
        name: "result",
        uri: "https://github.com/acme/demo/pull/1",
        text: "x",
        mimeType: "text/plain",
      }),
    ).toEqual({
      // an artifact of an orchestrator that does not type them is a file
      kind: "file",
      name: "result",
      uri: "https://github.com/acme/demo/pull/1",
      text: "x",
      mimeType: "text/plain",
    });
    expect(parseError({ message: "down", retryable: true })).toEqual({
      message: "down",
      retryable: true,
    });
    expect(parseError({ message: "down" })).toEqual({ message: "down", retryable: false });
  });

  it("a kept file: where it is served, its hash, size, name and preview (ADR 0032)", () => {
    const sha = "c".repeat(64);
    const href = `/api/threads/0198a1b2-0000-7000-8000-000000000001/artifacts/${sha}`;
    expect(
      parseArtifact({
        kind: "file",
        name: "chart",
        mimeType: "image/png",
        href,
        sha256: sha,
        size: 70,
        filename: "chart.png",
        preview: "image",
      }),
    ).toEqual({
      kind: "file",
      name: "chart",
      mimeType: "image/png",
      href,
      sha256: sha,
      size: 70,
      filename: "chart.png",
      preview: "image",
    });
    // an attachment only: the preview is null, and says so
    expect(
      parseArtifact({ kind: "file", name: "r", href, sha256: sha, size: 1, preview: null }),
    ).toMatchObject({ href, preview: null });
    // a file that was not kept has no href, and none of the rest is read
    expect(parseArtifact({ kind: "file", name: "r", sha256: sha, size: 1 })).toEqual({
      kind: "file",
      name: "r",
    });
    // an href that is not the API's route for this hash is dropped with the rest of the reference
    for (const bad of [
      `https://evil.example${href}`,
      `${href}?x`,
      href.replace(sha, "d".repeat(64)),
    ]) {
      expect(parseArtifact({ kind: "file", name: "r", href: bad, sha256: sha, size: 1 })).toEqual({
        kind: "file",
        name: "r",
      });
    }
    // only a file is one: a pull request that carries the fields is still a pull request
    expect(
      parseArtifact({ kind: "pull_request", name: "pr", href, sha256: sha, size: 1 }),
    ).not.toHaveProperty("href");
  });

  it("typed artifacts (docs/api/agui/steps/typed-artifacts.md): the kind and the fields of its card", () => {
    expect(
      parseArtifact({
        kind: "pull_request",
        name: "pull_request",
        url: "https://github.com/acme/demo/pull/12",
        number: 12,
        repository: "github.com/acme/demo",
        branch: "agent/fix",
        at: "2026-09-30T10:00:00Z",
      }),
    ).toEqual({
      kind: "pull_request",
      name: "pull_request",
      url: "https://github.com/acme/demo/pull/12",
      number: 12,
      repository: "github.com/acme/demo",
      branch: "agent/fix",
      at: "2026-09-30T10:00:00Z",
    });
    expect(
      parseArtifact({
        kind: "branch",
        name: "branch",
        repository: "github.com/acme/demo",
        branch: "agent/fix",
        sha: "0000000000000000000000000000000000000001",
        shortSha: "0000000",
      }),
    ).toMatchObject({ kind: "branch", branch: "agent/fix", shortSha: "0000000" });
    expect(parseArtifact({ kind: "checks", name: "checks", passed: false })).toMatchObject({
      kind: "checks",
      passed: false,
    });
    // a kind this UI does not know is a file; a URL that is not https is dropped
    expect(parseArtifact({ kind: "diagram", name: "d" })).toEqual({ kind: "file", name: "d" });
    expect(
      parseArtifact({ kind: "pull_request", name: "pr", url: "http://example.com/pull/1" }),
    ).toEqual({ kind: "pull_request", name: "pr" });
    expect(
      parseArtifact({ kind: "pull_request", name: "pr", url: "javascript:alert(1)", number: -1 }),
    ).toEqual({ kind: "pull_request", name: "pr" });
  });

  it("`at`, when it is a time, on every activity", () => {
    const at = "2026-09-30T10:00:00.123Z";
    expect(parseStatus({ status: "working", at })).toEqual({ status: "working", at });
    expect(parseStatus({ status: "working", at: "yesterday-ish" })).toEqual({ status: "working" });
    expect(parseError({ message: "down", at })).toMatchObject({ at });
    expect(parseArtifact({ name: "x", at })).toMatchObject({ at });
  });
});

describe("reading the verification gate's activities (ADR 0018)", () => {
  const check = {
    source: "agent_checks",
    attempt: 1,
    status: "failed",
    commit: "0000000000000000000000000000000000000001",
    summary: "1 test failed",
    findings: ["tests::login fails: expected 200, got 500"],
    actor: { type: "system", name: "orchestrator" },
  };

  it("a check keeps what the schema names and ignores the rest", () => {
    expect(parseCheck({ ...check, futureField: { deep: true }, name: "build" })).toEqual({
      source: "agent_checks",
      attempt: 1,
      status: "failed",
      name: "build",
      commit: "0000000000000000000000000000000000000001",
      summary: "1 test failed",
      stale: false,
      findings: ["tests::login fails: expected 200, got 500"],
      actor: { type: "system", name: "orchestrator" },
    });
    expect(parseCheck({ source: "ci", attempt: 2, status: "pending" })).toEqual({
      source: "ci",
      attempt: 2,
      status: "pending",
      stale: false,
      findings: [],
    });
    expect(parseCheck({ source: "ci", attempt: 2, status: "passed", stale: true })).toMatchObject({
      stale: true,
    });
    // `stale` is only ever `true`
    expect(parseCheck({ source: "ci", attempt: 2, status: "passed", stale: "yes" })).toMatchObject({
      stale: false,
    });
  });

  it("a check that is not one renders nothing: no source, attempt or known status", () => {
    for (const bad of [
      null,
      "failed",
      [],
      {},
      { ...check, source: undefined },
      { ...check, source: "" },
      { ...check, source: 7 },
      { ...check, attempt: 0 },
      { ...check, attempt: 1.5 },
      { ...check, attempt: "1" },
      { ...check, attempt: undefined },
      { ...check, status: "exploding" },
      { ...check, status: undefined },
    ]) {
      expect(parseCheck(bad)).toBeNull();
    }
  });

  it("findings that are not text are dropped, not guessed; a list that is not a list is empty", () => {
    expect(
      parseCheck({ ...check, findings: ["a", 1, null, { x: 1 }, ["b"], "c"] })?.findings,
    ).toEqual(["a", "c"]);
    expect(parseCheck({ ...check, findings: "one big string" })?.findings).toEqual([]);
    expect(parseCheck({ ...check, findings: { 0: "a" } })?.findings).toEqual([]);
    // a hostile list is read only so far
    const many = Array.from({ length: 5000 }, (_, i) => `finding ${i}`);
    expect(parseCheck({ ...check, findings: many })?.findings).toHaveLength(100);
  });

  it("strings that are not strings are absent", () => {
    expect(parseCheck({ ...check, summary: 4, commit: {}, name: [] })).toMatchObject({
      status: "failed",
    });
    const parsed = parseCheck({ ...check, summary: 4, commit: {}, name: [] });
    expect(parsed).not.toHaveProperty("summary");
    expect(parsed).not.toHaveProperty("commit");
    expect(parsed).not.toHaveProperty("name");
  });

  it("a rework says which attempt starts, of how many, and what was sent back", () => {
    expect(
      parseRework({
        attempt: 2,
        maxAttempts: 3,
        findings: [
          { source: "agent_checks", findings: ["a", "b", 3], extra: 1 },
          { source: "ci", findings: [] },
          { findings: ["no source"] },
          "junk",
        ],
        futureField: 1,
      }),
    ).toEqual({
      attempt: 2,
      maxAttempts: 3,
      findings: [
        { source: "agent_checks", findings: ["a", "b"] },
        { source: "ci", findings: [] },
      ],
    });
    expect(parseRework({ attempt: 3, maxAttempts: 3 })).toEqual({
      attempt: 3,
      maxAttempts: 3,
      findings: [],
    });
    expect(parseRework({ attempt: 3, maxAttempts: 3, findings: "none" })?.findings).toEqual([]);
  });

  it("a rework without its attempts renders nothing", () => {
    for (const bad of [
      null,
      [],
      {},
      { attempt: 2 },
      { maxAttempts: 3 },
      { attempt: 0, maxAttempts: 3 },
    ]) {
      expect(parseRework(bad)).toBeNull();
    }
  });

  it("the job of a snapshot: attempt, attempts there are, sources, and the commit once pushed", () => {
    expect(
      parseJob({ attempt: 2, maxAttempts: 3, gate: ["agent_checks", 4], sha: "abc", extra: 1 }),
    ).toEqual({ attempt: 2, maxAttempts: 3, gate: ["agent_checks"], sha: "abc" });
    expect(parseJob({ attempt: 1, maxAttempts: 3 })).toEqual({
      attempt: 1,
      maxAttempts: 3,
      gate: [],
    });
    // no gate, no job: absent, or not a job
    for (const bad of [
      undefined,
      null,
      "2/3",
      [],
      {},
      { attempt: 1 },
      { attempt: 0, maxAttempts: 3 },
    ]) {
      expect(parseJob(bad)).toBeNull();
    }
  });
});

describe("reading a CI report (ADR 0017)", () => {
  const ci = {
    name: "ci/build",
    conclusion: "failure",
    passed: false,
    sha: "0000000000000000000000000000000000000001",
    shortSha: "0000000",
    provider: "generic",
    repository: "github.com/acme/demo",
    branch: "agent/fix",
    url: "https://ci.example.com/runs/1",
    summary: "1 test failed: tests::login",
    actor: { type: "system", name: "orchestrator" },
  };

  it("keeps what the schema names and ignores the rest", () => {
    expect(parseCi({ ...ci, futureField: { deep: [1] }, extra: "x" })).toEqual({
      name: "ci/build",
      conclusion: "failure",
      passed: false,
      sha: "0000000000000000000000000000000000000001",
      shortSha: "0000000",
      provider: "generic",
      repository: "github.com/acme/demo",
      branch: "agent/fix",
      url: "https://ci.example.com/runs/1",
      summary: "1 test failed: tests::login",
      actor: { type: "system", name: "orchestrator" },
    });
  });

  it("branch, url, summary and actor are optional", () => {
    const { branch, url, summary, actor, ...required } = ci;
    expect(parseCi(required)).toEqual(required);
  });

  it("a report that is not one renders nothing: every required member is needed", () => {
    for (const key of [
      "name",
      "conclusion",
      "passed",
      "sha",
      "shortSha",
      "provider",
      "repository",
    ] as const) {
      const { [key]: _gone, ...rest } = ci;
      expect(parseCi(rest), `without ${key}`).toBeNull();
    }
    expect(parseCi({ ...ci, name: "" })).toBeNull();
    expect(parseCi({ ...ci, name: 7 })).toBeNull();
    expect(parseCi({ ...ci, passed: "false" })).toBeNull();
    expect(parseCi({ ...ci, conclusion: null })).toBeNull();
    expect(parseCi({})).toBeNull();
    expect(parseCi(null)).toBeNull();
    expect(parseCi("ci/build")).toBeNull();
    expect(parseCi([ci])).toBeNull();
  });

  it("a conclusion it does not know is kept: `passed` says how it counts", () => {
    expect(parseCi({ ...ci, conclusion: "future_thing", passed: true })).toMatchObject({
      conclusion: "future_thing",
      passed: true,
    });
  });

  it("optional strings that are not strings are absent", () => {
    const read = parseCi({ ...ci, branch: 4, summary: { a: 1 }, url: ["https://x.example"] });
    expect(read).not.toHaveProperty("branch");
    expect(read).not.toHaveProperty("summary");
    expect(read).not.toHaveProperty("url");
  });

  it("a url that is not http(s) is dropped, whatever it looks like", () => {
    for (const url of [
      "javascript:alert(1)",
      "JaVaScRiPt:alert(1)",
      " javascript:alert(1)",
      "java\tscript:alert(1)",
      "data:text/html,<script>alert(1)</script>",
      "file:///etc/passwd",
      "blob:https://ci.example.com/x",
      "vbscript:x",
      "mailto:a@example.com",
      "//ci.example.com/runs/1",
      "/runs/1",
      "ci.example.com/runs/1",
      "https://user@evil.example/",
      "",
    ]) {
      expect(parseCi({ ...ci, url }), url).not.toHaveProperty("url");
      expect(parseCi({ ...ci, url })?.name, url).toBe("ci/build");
    }
    expect(parseCi({ ...ci, url: "http://ci.example.com/runs/1" })?.url).toBe(
      "http://ci.example.com/runs/1",
    );
    expect(parseCi({ ...ci, url: "HTTPS://ci.example.com/runs/1" })?.url).toBe(
      "https://ci.example.com/runs/1",
    );
  });
});

describe("thread.uiCatalog of a snapshot", () => {
  const digest = `sha256:${"a".repeat(64)}`;

  it("is read when it is a catalog this build can compare", () => {
    expect(
      parseUiCatalog({ catalogId: "https://x.test/c", version: 2, digest, extra: true }),
    ).toEqual({ catalogId: "https://x.test/c", version: 2, digest });
  });

  it("is nothing for anything else: it is not guessed", () => {
    for (const v of [
      undefined,
      null,
      "text",
      [],
      {},
      { catalogId: "https://x.test/c", version: 2 },
      { catalogId: "https://x.test/c", version: 0, digest },
      { catalogId: "https://x.test/c", version: 1.5, digest },
      { catalogId: "https://x.test/c", version: "2", digest },
      { catalogId: "", version: 2, digest },
      { catalogId: "https://x.test/c", version: 2, digest: "sha256:ABC" },
      { catalogId: "https://x.test/c", version: 2, digest: `SHA256:${"a".repeat(64)}` },
    ]) {
      expect(parseUiCatalog(v), JSON.stringify(v)).toBeNull();
    }
  });
});

describe("an action's context and the answer it may be", () => {
  const base = { surfaceId: "s1", name: "answer", sourceComponentId: "pick" };

  it("parseAction keeps the context when it is an object, and drops anything else", () => {
    expect(parseAction({ ...base, context: { choice: "a" } })).toEqual({
      ...base,
      context: { choice: "a" },
    });
    expect(parseAction({ ...base, context: [1] })).toEqual(base);
    expect(parseAction({ ...base, context: "x" })).toEqual(base);
    expect(parseAction(base)).toEqual(base);
  });

  it("parseAnswers is an action whose context has the answers of a Choices", () => {
    expect(
      parseAnswers({
        ...base,
        at: "2027-01-15T08:00:07Z",
        actor: { type: "user", name: "alice@example.com" },
        context: {
          answers: [
            { id: "db", values: ["pg"] },
            { id: "a", values: [], other: "x" },
          ],
        },
      }),
    ).toEqual({
      surfaceId: "s1",
      sourceComponentId: "pick",
      answers: [
        { id: "db", values: ["pg"] },
        { id: "a", values: [], other: "x" },
      ],
      actor: { type: "user", name: "alice@example.com" },
      at: "2027-01-15T08:00:07Z",
    });
  });

  it("parseAnswers is null for a button's action and for anything that is not an answer", () => {
    expect(parseAnswers({ ...base, context: { choice: "a" } })).toBeNull();
    expect(parseAnswers({ ...base, context: { answers: [{ id: 1, values: [] }] } })).toBeNull();
    expect(parseAnswers(base)).toBeNull();
    expect(parseAnswers("x")).toBeNull();
    expect(parseAnswers({ context: { answers: [{ id: "a", values: [] }] } })).toBeNull();
  });
});

describe("vymalo.step (ADR 0025)", () => {
  const step = {
    id: "T/tool:c2",
    path: ["T/root"],
    kind: "subagent",
    label: "OpenCode",
    state: "running",
    icon: "agent",
    detail: "plan: 1 of 3 done",
    startedAt: "2027-01-15T08:00:03Z",
    at: "2027-01-15T08:00:04Z",
    actor: { type: "agent", name: "coder", extra: 1 },
    unknown: true,
  };

  it("keeps what the activity says and drops what it does not", () => {
    expect(parseStep(step)).toEqual({
      id: "T/tool:c2",
      path: ["T/root"],
      kind: "subagent",
      label: "OpenCode",
      state: "running",
      icon: "agent",
      detail: "plan: 1 of 3 done",
      startedAt: "2027-01-15T08:00:03Z",
      at: "2027-01-15T08:00:04Z",
      actor: { type: "agent", name: "coder" },
    });
  });

  it("needs an id, a label and a state it knows, and is nothing without them", () => {
    expect(parseStep({ ...step, id: "" })).toBeNull();
    expect(parseStep({ ...step, id: undefined })).toBeNull();
    expect(parseStep({ ...step, label: undefined })).toBeNull();
    expect(parseStep({ ...step, state: "exploded" })).toBeNull();
    expect(parseStep({ ...step, state: undefined })).toBeNull();
    expect(parseStep("a step")).toBeNull();
    expect(parseStep(null)).toBeNull();
    expect(parseStep([step])).toBeNull();
  });

  it("reads input, output and ioDropped (ADR 0030) as they are logged", () => {
    const io = {
      input: { query: "Stephane Segning", limit: 3, nested: { a: [1, 2] } },
      output: { text: "1. a result", truncated: true, bytes: 50_000, error: true, extra: 1 },
      ioDropped: true,
    };
    expect(parseStep({ ...step, ...io })).toMatchObject({
      input: { query: "Stephane Segning", limit: 3, nested: { a: [1, 2] } },
      output: { text: "1. a result", truncated: true, bytes: 50_000, error: true },
      ioDropped: true,
    });
    // a step that carries none is a step as before
    const plain = parseStep(step);
    expect(plain).not.toHaveProperty("input");
    expect(plain).not.toHaveProperty("output");
    expect(plain).not.toHaveProperty("ioDropped");
    // only what the shape allows is kept of an output
    expect(parseStep({ ...step, output: { text: "x" } })?.output).toEqual({ text: "x" });
  });

  it("drops a member of the wrong shape and keeps the step", () => {
    for (const bad of ["a string", 7, null, [1, 2], {}]) {
      const read = parseStep({ ...step, input: bad });
      expect(read?.id).toBe("T/tool:c2");
      expect(read).not.toHaveProperty("input");
    }
    for (const bad of ["a string", null, [], {}, { text: 7 }, { truncated: true }]) {
      const read = parseStep({ ...step, output: bad });
      expect(read?.id).toBe("T/tool:c2");
      expect(read).not.toHaveProperty("output");
    }
    const odd = parseStep({
      ...step,
      output: { text: "t", truncated: "yes", bytes: -3, error: 1 },
    });
    expect(odd?.output).toEqual({ text: "t" });
    expect(parseStep({ ...step, output: { text: "t", bytes: 1.5 } })?.output).toEqual({
      text: "t",
    });
    expect(parseStep({ ...step, ioDropped: "yes" })).not.toHaveProperty("ioDropped");
  });

  it("keeps an empty output text (an error with no words) and knows an input that was cut", () => {
    expect(parseStep({ ...step, output: { text: "", error: true } })?.output).toEqual({
      text: "",
      error: true,
    });
    expect(inputCut({ _cut: true, bytes: 18432 })).toEqual({ bytes: 18432 });
    expect(inputCut({ _cut: true })).toEqual({ bytes: 0 });
    // an input that happens to have a `_cut` among its arguments is not the marker
    expect(inputCut({ _cut: true, bytes: 1, other: 2 })).toBeNull();
    expect(inputCut({ _cut: "yes", bytes: 1 })).toBeNull();
    expect(inputCut({ query: "x" })).toBeNull();
  });

  it("reads every state of the extension", () => {
    for (const state of ["running", "waiting", "completed", "failed", "canceled"]) {
      expect(parseStep({ ...step, state })?.state).toBe(state);
    }
  });

  it("reads an unknown kind as a tool, and an empty label as a label", () => {
    expect(parseStep({ ...step, kind: "mystery" })?.kind).toBe("tool");
    expect(parseStep({ ...step, kind: undefined })?.kind).toBe("tool");
    expect(parseStep({ ...step, label: "" })?.label).toBe("");
  });

  it("ignores an icon outside the vocabulary; the orchestrator's mcp-server:<id> is the server of the step", () => {
    expect(parseStep({ ...step, icon: "mcp-server:search" })).not.toHaveProperty("icon");
    expect(parseStep({ ...step, icon: "mcp-server:search" })?.server).toBe("search");
    expect(parseStep({ ...step, icon: 7 })).not.toHaveProperty("icon");
    expect(parseStep({ ...step, icon: 7 })).not.toHaveProperty("server");
    for (const icon of ["agent", "read", "edit", "delete", "move", "search", "execute", "think"]) {
      expect(parseStep({ ...step, icon })?.icon).toBe(icon);
    }
    for (const icon of ["fetch", "web", "git", "test", "file", "tool", "opencode"]) {
      expect(parseStep({ ...step, icon })?.icon).toBe(icon);
    }
    // a name that only starts like it is outside the vocabulary
    expect(parseStep({ ...step, icon: "opencode-pro" })).not.toHaveProperty("icon");
  });

  it("reads a path that is not a list of strings as the top level, and drops the strays", () => {
    expect(parseStep({ ...step, path: "T/root" })?.path).toEqual([]);
    expect(parseStep({ ...step, path: undefined })?.path).toEqual([]);
    expect(parseStep({ ...step, path: ["a", 7, "b", null] })?.path).toEqual(["a", "b"]);
  });

  it("keeps a time only when a Date can read it", () => {
    expect(parseStep({ ...step, startedAt: "yesterday", at: "soon" })).not.toHaveProperty("at");
    expect(parseStep({ ...step, startedAt: "yesterday" })).not.toHaveProperty("startedAt");
  });

  it("keeps a detail that is empty out", () => {
    expect(parseStep({ ...step, detail: "" })).not.toHaveProperty("detail");
    expect(parseStep({ ...step, detail: 3 })).not.toHaveProperty("detail");
  });
});

describe("the MCP server a step is a call of (thread-tools/v1, ADR 0024)", () => {
  it("is the id after mcp-server:, when it is a server id", () => {
    expect(serverOfIcon("mcp-server:websearch")).toBe("websearch");
    expect(serverOfIcon("mcp-server:a-1")).toBe("a-1");
    for (const icon of [
      undefined,
      "",
      "tool",
      "mcp-server:",
      "mcp-server:Web",
      "mcp-server:-x",
      "mcp-server:a_b",
      "mcp-server:a/b",
      "mcp-server:https://tracker.example/x.svg",
      "mcp-server:data:image/png;base64,AAAA",
      `mcp-server:${"a".repeat(32)}`,
      "MCP-SERVER:x",
    ]) {
      expect(serverOfIcon(icon), String(icon)).toBeUndefined();
    }
  });

  it("is drawn from the id and nothing else: a step's label or detail never names a server", () => {
    const step = { id: "T/tool:1", label: "Web search \u00b7 search", state: "completed" };
    expect(parseStep(step)).not.toHaveProperty("server");
    expect(parseStep({ ...step, icon: "mcp-server:websearch" })?.server).toBe("websearch");
  });
});

describe("vymalo.tools", () => {
  it("reads the ids that came and the ids that went, with the actor and the time", () => {
    expect(
      parseTools({
        attached: ["websearch", "docs"],
        at: "2027-01-15T08:00:02Z",
        actor: { type: "user", name: "alice@example.com" },
      }),
    ).toEqual({
      attached: ["websearch", "docs"],
      at: "2027-01-15T08:00:02Z",
      actor: { type: "user", name: "alice@example.com" },
    });
    expect(parseTools({ detached: ["docs"] })).toEqual({ detached: ["docs"] });
  });

  it("keeps only server ids, and is nothing when no id is left", () => {
    expect(parseTools({ attached: ["ok", "Not an id", 7, null, "https://x.example"] })).toEqual({
      attached: ["ok"],
    });
    expect(parseTools({ attached: [] })).toBeNull();
    expect(parseTools({ attached: "websearch" })).toBeNull();
    expect(parseTools({})).toBeNull();
    expect(parseTools("websearch")).toBeNull();
    expect(parseTools(null)).toBeNull();
  });

  it("reads thread.tools of a snapshot: the ids, or nothing when there are none", () => {
    expect(parseToolIds(["a", "b"])).toEqual(["a", "b"]);
    expect(parseToolIds([])).toBeUndefined();
    expect(parseToolIds(undefined)).toBeUndefined();
    expect(parseToolIds("a")).toBeUndefined();
    expect(parseToolIds(["a", 1, "B"])).toEqual(["a"]);
  });
});

describe("vymalo.suggestions (ADR 0035, amended 2026-11-28)", () => {
  it("reads the job and its suggestions, with the actor and the time", () => {
    expect(
      parseSuggestions({
        job: 2,
        suggestions: ["Run the tests", "Open a pull request"],
        at: "2027-01-15T08:00:08Z",
        actor: { type: "system", name: "orchestrator" },
      }),
    ).toEqual({
      job: 2,
      suggestions: ["Run the tests", "Open a pull request"],
      at: "2027-01-15T08:00:08Z",
      actor: { type: "system", name: "orchestrator" },
    });
  });

  it("drops what the contract does not allow, and is nothing when no suggestion is left", () => {
    const long = "x".repeat(81);
    expect(
      parseSuggestions({ job: 1, suggestions: ["  ok  ", long, 7, "", "also ok", "third"] }),
    ).toEqual({ job: 1, suggestions: ["ok", "also ok", "third"] });
    expect(parseSuggestions({ job: 1, suggestions: [] })).toBeNull();
    expect(parseSuggestions({ job: 1, suggestions: [long, 7] })).toBeNull();
    expect(parseSuggestions({ job: 0, suggestions: ["ok"] })).toBeNull();
    expect(parseSuggestions({ suggestions: ["ok"] })).toBeNull();
    expect(parseSuggestions({ job: 1, suggestions: "ok" })).toBeNull();
    expect(parseSuggestions(null)).toBeNull();
  });
});

describe("vymalo.ask (ADR 0026)", () => {
  const started = {
    ask: 1,
    agent: "coder",
    by: "main",
    depth: 1,
    text: "coordinate researcher",
    stepId: "ask-1",
    state: "running",
    startedAt: "2027-01-15T08:00:03Z",
    at: "2027-01-15T08:00:03Z",
  };

  it("reads what was asked of whom, who asked and how it stands", () => {
    expect(parseAsk(started)).toEqual(started);
    expect(parseAsk({ ...started, by: "ask:2", depth: 2, parentStepId: "ask-2" })).toMatchObject({
      by: "ask:2",
      depth: 2,
      parentStepId: "ask-2",
    });
  });

  it("keeps what the end says: the answer, the question back, the error, the artifacts by name", () => {
    expect(
      parseAsk({
        ...started,
        state: "input_required",
        answer: "partial",
        question: "Which branch?",
        error: "x",
        artifacts: [
          { name: "pitch.png", uri: "https://example.org/p.png", mimeType: "image/png", extra: 1 },
          { name: "" },
          { uri: "https://example.org/nameless" },
          "not an object",
          { name: "bare" },
        ],
        actor: { type: "agent", name: "coder" },
      }),
    ).toMatchObject({
      state: "input_required",
      answer: "partial",
      question: "Which branch?",
      error: "x",
      artifacts: [
        { name: "pitch.png", uri: "https://example.org/p.png", mimeType: "image/png" },
        { name: "bare" },
      ],
      actor: { type: "agent", name: "coder" },
    });
  });

  it("every state of the contract is read, and a state it does not know is nothing", () => {
    for (const state of [
      "running",
      "completed",
      "input_required",
      "auth_required",
      "failed",
      "rejected",
      "canceled",
      "timed_out",
    ]) {
      expect(parseAsk({ ...started, state })?.state).toBe(state);
    }
    expect(parseAsk({ ...started, state: "exploding" })).toBeNull();
  });

  it("is nothing without an ask number, an agent or a step id; a wrong 'by' is the thread's agent", () => {
    expect(parseAsk({ ...started, ask: 0 })).toBeNull();
    expect(parseAsk({ ...started, ask: "1" })).toBeNull();
    expect(parseAsk({ ...started, agent: "" })).toBeNull();
    expect(parseAsk({ ...started, stepId: undefined })).toBeNull();
    expect(parseAsk("ask")).toBeNull();
    expect(parseAsk(null)).toBeNull();
    expect(parseAsk({ ...started, by: "ask:0" })?.by).toBe("main");
    expect(parseAsk({ ...started, by: "somebody" })?.by).toBe("main");
    expect(parseAsk({ ...started, depth: -1 })?.depth).toBe(1);
  });
});

describe("a trusted request (ADR 0083)", () => {
  const request = {
    component: "McpCredential",
    hints: { name: "My search", scopes: ["search.read"], expiresInDays: 30 },
    at: "2027-01-15T08:00:00Z",
    actor: { type: "agent", name: "coder" },
  };

  it("reads the component, the agent's hints, the time and who asked", () => {
    expect(parseTrustedRequest(request)).toEqual({
      component: "McpCredential",
      hints: { name: "My search", scopes: ["search.read"], expiresInDays: 30 },
      actor: { type: "agent", name: "coder" },
      at: "2027-01-15T08:00:00Z",
    });
  });

  it("reads a component this build does not draw, so the card can say so in words", () => {
    expect(parseTrustedRequest({ component: "ApiKeyCreate", hints: {} })?.component).toBe(
      "ApiKeyCreate",
    );
  });

  it("is nothing without a component, and a request with no hints has an empty object", () => {
    expect(parseTrustedRequest({ hints: { name: "x" } })).toBeNull();
    expect(parseTrustedRequest({ component: "" })).toBeNull();
    expect(parseTrustedRequest({ component: 7 })).toBeNull();
    expect(parseTrustedRequest(null)).toBeNull();
    expect(parseTrustedRequest({ component: "McpCredential" })?.hints).toEqual({});
  });

  it("drops a hint out of the contract's bounds and keeps the card", () => {
    const long = "x".repeat(81);
    const read = parseTrustedRequest({
      component: "McpCredential",
      hints: {
        name: long,
        scopes: ["search.read", "has space", "back\\slash", 'quo"te', 7, ""],
        expiresInDays: 3651,
      },
    });
    expect(read?.hints).toEqual({ scopes: ["search.read"] });
    expect(
      parseTrustedRequest({ component: "McpCredential", hints: { name: long } })?.hints,
    ).toEqual({});
    // 32 scopes at most, each of at most 128 visible ASCII characters
    const many = Array.from({ length: 40 }, (_, i) => `s${i}`);
    expect(
      parseTrustedRequest({ component: "McpCredential", hints: { scopes: many } })?.hints.scopes,
    ).toHaveLength(32);
    expect(
      parseTrustedRequest({ component: "McpCredential", hints: { scopes: ["a".repeat(129)] } })
        ?.hints.scopes,
    ).toBeUndefined();
    expect(
      parseTrustedRequest({ component: "McpCredential", hints: { expiresInDays: 1.5 } })?.hints
        .expiresInDays,
    ).toBeUndefined();
    expect(
      parseTrustedRequest({ component: "McpCredential", hints: { expiresInDays: 0 } })?.hints
        .expiresInDays,
    ).toBeUndefined();
  });

  it("a name with a control character is dropped, as the contract refuses it", () => {
    expect(
      parseTrustedRequest({ component: "McpCredential", hints: { name: "a\nb" } })?.hints.name,
    ).toBeUndefined();
  });
});

describe("a limit that held the run (docs/api/limits.md)", () => {
  it("is read with its action, its numbers and the server's words", () => {
    expect(
      parseLimit({
        action: "deferred",
        code: "over_limit",
        limit: "tokens_per_month",
        inUse: 150,
        max: 100,
        until: "2027-01-01T00:00:00Z",
        message: "You are over a limit.",
        extra: 1,
      }),
    ).toEqual({
      action: "deferred",
      code: "over_limit",
      limit: "tokens_per_month",
      inUse: 150,
      max: 100,
      until: "2027-01-01T00:00:00Z",
      message: "You are over a limit.",
    });
  });

  it("is nothing without its action, its code, its limit or its words", () => {
    const whole = {
      action: "stopped",
      code: "allowance_spent",
      limit: "tokens_per_month",
      message: "Stopped.",
    };
    expect(parseLimit(whole)).not.toBeNull();
    for (const missing of ["action", "code", "limit", "message"]) {
      expect(parseLimit({ ...whole, [missing]: undefined })).toBeNull();
    }
    expect(parseLimit({ ...whole, action: "paused" })).toBeNull();
    expect(parseLimit(null)).toBeNull();
  });
});
