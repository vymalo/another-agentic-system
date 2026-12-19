import { describe, expect, it } from "vitest";
import { userMessage } from "@/features/chat/lib/agui/live-runs";
import { parseOrigin } from "@/features/chat/lib/agui/vymalo";
import type { ApiSchedule } from "@/lib/api/types";
import {
  buildCreate,
  EMPTY_FIELDS,
  failureOf,
  forAgent,
  instantOf,
  isSpent,
  noticeOf,
  type ScheduleFields,
  stoppedWords,
  threadPath,
  timetableLine,
  validate,
  when,
} from "./schedules";

const NOW = new Date("2026-12-05T10:00:00Z");

const cron = (over: Partial<ScheduleFields> = {}): ScheduleFields => ({
  ...EMPTY_FIELDS,
  agent: "coder",
  prompt: "summarise the news",
  cron: "0 9 * * mon",
  ...over,
});

const schedule = (over: Partial<ApiSchedule> = {}): ApiSchedule => ({
  id: "s-abcdefghijkl",
  source: "orchestrator",
  agent: "coder",
  prompt: "summarise the news",
  timetable: { kind: "cron", cron: "0 9 * * mon", zone: "Europe/Paris" },
  createdAt: "2026-12-05T10:00:00Z",
  credential: { kind: "person" },
  state: "active",
  nextDue: "2026-12-07T08:00:00Z",
  ...over,
});

describe("validate", () => {
  it("accepts a cron schedule and a future instant", () => {
    expect(validate(cron(), NOW)).toBeNull();
    expect(validate(cron({ kind: "at", at: "2999-01-01T09:30" }), NOW)).toBeNull();
  });

  it("names the field of the first thing it can see wrong", () => {
    expect(validate(cron({ agent: "" }), NOW)?.field).toBe("agent");
    expect(validate(cron({ prompt: "  \n" }), NOW)?.field).toBe("prompt");
    expect(validate(cron({ cron: "" }), NOW)?.field).toBe("cron");
    expect(validate(cron({ cron: "0 9 * *" }), NOW)).toMatchObject({
      field: "cron",
      message: expect.stringContaining("five fields"),
    });
    expect(validate(cron({ cron: "x".repeat(201) }), NOW)?.message).toContain("at most 200");
    expect(validate(cron({ kind: "at", at: "" }), NOW)?.field).toBe("at");
    expect(validate(cron({ kind: "at", at: "2001-01-01T09:30" }), NOW)).toMatchObject({
      field: "at",
      message: expect.stringContaining("past"),
    });
  });

  it("leaves a cron that is five fields but wrong to the server", () => {
    expect(validate(cron({ cron: "99 99 * * *" }), NOW)).toBeNull();
  });
});

describe("buildCreate", () => {
  it("trims, joins the cron fields with one space and drops an empty zone", () => {
    expect(buildCreate(cron({ agent: " coder ", cron: " 0  9 * *  mon ", zone: " " }))).toEqual({
      agent: "coder",
      prompt: "summarise the news",
      timetable: { kind: "cron", cron: "0 9 * * mon" },
    });
    expect(buildCreate(cron({ zone: "Europe/Paris" })).timetable).toEqual({
      kind: "cron",
      cron: "0 9 * * mon",
      zone: "Europe/Paris",
    });
  });

  it("sends an `at` as an RFC 3339 instant in UTC and no cron or zone", () => {
    const body = buildCreate(cron({ kind: "at", at: "2999-01-01T09:30", cron: "ignored" }));
    expect(body.timetable.kind).toBe("at");
    expect(body.timetable.at).toBe(new Date("2999-01-01T09:30").toISOString());
    expect(body.timetable.at).toMatch(/Z$/);
    expect(body.timetable.cron).toBeUndefined();
    expect(body.timetable.zone).toBeUndefined();
  });

  it("keeps the prompt as typed", () => {
    expect(buildCreate(cron({ prompt: "  two\nlines  " })).prompt).toBe("  two\nlines  ");
  });
});

describe("instantOf", () => {
  it("reads a datetime-local value and nothing else", () => {
    expect(instantOf("2026-12-25T09:30")).toBeInstanceOf(Date);
    expect(instantOf("2026-12-25T09:30:15")).toBeInstanceOf(Date);
    expect(instantOf("2026-12-25")).toBeNull();
    expect(instantOf("tomorrow")).toBeNull();
    expect(instantOf("")).toBeNull();
  });
});

describe("failureOf", () => {
  const limit = 50;
  it.each([
    ["empty_prompt", "prompt", "prompt"],
    ["prompt_too_long", "prompt", "prompt"],
    ["unknown_agent", "agent", "agent"],
    ["bad_cron", "timetable.cron", "cron"],
    ["never_fires", "timetable.cron", "cron"],
    ["bad_zone", "timetable.zone", "zone"],
    ["at_in_past", "timetable.at", "at"],
  ])("a 422 %s is about the field %s: %s", (code, at, field) => {
    const failure = failureOf({ status: 422, code, at, detail: "server words" }, { limit });
    expect(failure.field).toBe(field);
    expect(failure.reread).toBe(false);
    // the words are the web's, written for the code: never a guess from the server's message
    expect(failure.message).not.toBe("");
    expect(failure.message).not.toContain("server words");
  });

  it("tells a code it does not know in the server's words, with the field when it names one", () => {
    expect(
      failureOf({ status: 422, code: "new_rule", at: "prompt", detail: "words" }, { limit }),
    ).toEqual({
      message: "words",
      reread: false,
      field: "prompt",
    });
  });

  it("says too_many_schedules with the limit, and reads the list again", () => {
    const failure = failureOf({ status: 409, code: "too_many_schedules" }, { limit });
    expect(failure.message).toContain("50 schedules");
    expect(failure.reread).toBe(true);
    expect(failure.field).toBeUndefined();
  });

  it("says a 403 is about the agent, and a 404 reads again", () => {
    expect(failureOf({ status: 403 }, { limit }).field).toBe("agent");
    expect(failureOf({ status: 404 }, { limit }).reread).toBe(true);
  });

  it("falls back to the status for anything else", () => {
    expect(failureOf({ status: 503 }, { limit }).message).toContain("Try again");
    expect(failureOf({ status: 0 }, { limit }).message).toContain("Try again");
  });
});

describe("how a schedule is told", () => {
  it("a cron is its expression and zone, an `at` is once", () => {
    expect(timetableLine(schedule())).toBe("0 9 * * mon (Europe/Paris)");
    expect(timetableLine(schedule({ timetable: { kind: "at", at: "2026-12-25T09:30:00Z" } }))).toBe(
      "Once, 25 Dec 2026, 09:30 UTC",
    );
    expect(when("not a time")).toBe("not a time");
  });

  it("is spent when it has no next time, and has a thread once it fired", () => {
    expect(isSpent(schedule())).toBe(false);
    const { nextDue: _gone, ...spent } = schedule();
    expect(isSpent(spent)).toBe(true);
    // a stopped schedule has no next time and is not "done": it says why it stopped
    const stopped = schedule({ state: "stopped", stoppedReason: "key_gone" });
    const { nextDue: _next, ...noNext } = stopped;
    expect(isSpent(noNext)).toBe(false);
    expect(stoppedWords(noNext)).toContain("revoked");
    expect(stoppedWords(schedule())).toBeNull();
    expect(threadPath(schedule())).toBeNull();
    expect(threadPath(schedule({ threadId: "t 1/2" }))).toBe("/threads/t%201%2F2");
  });

  it("says why a schedule is stopped, held or skipped, and what the person can do", () => {
    expect(noticeOf(schedule())).toBeNull();
    const stopped = noticeOf(
      schedule({
        state: "stopped",
        stoppedReason: "key_expired",
        stoppedAt: "2026-12-06T08:00:00Z",
      }),
    );
    expect(stopped).toMatchObject({ tone: "stopped", word: "Stopped", at: "2026-12-06T08:00:00Z" });
    expect(stopped?.reason).toBe("The API key that made it expired.");
    expect(stopped?.advice).toContain("Delete it");
    // a one-time schedule that could not fire says so, and is not the same as one that lost its right
    const missed = noticeOf(
      schedule({ state: "stopped", stoppedReason: "missed", stoppedAt: "2026-12-07T08:00:00Z" }),
    );
    expect(missed).toMatchObject({ tone: "stopped", word: "Stopped" });
    expect(missed?.reason).toBe("Its one time passed and it could not send, so it never ran.");
    expect(missed?.advice).toContain("did not send");
    // a reason this build does not know is still said, never blank
    expect(noticeOf(schedule({ state: "stopped", stoppedReason: "new_one" }))?.reason).toContain(
      "no longer has the right",
    );
    const blocked = noticeOf(
      schedule({ lastRefusal: "blocked", lastRefusalAt: "2026-12-07T08:00:00Z" }),
    );
    expect(blocked).toMatchObject({ tone: "held", word: "Held" });
    expect(blocked?.advice).toContain("not sent late");
    expect(noticeOf(schedule({ pausedByBlock: true }))).toMatchObject({
      tone: "held",
      word: "Held",
    });
    expect(
      noticeOf(schedule({ state: "stopped", stoppedReason: "key_gone", pausedByBlock: true }))
        ?.tone,
    ).toBe("stopped");
    const stale = noticeOf(
      schedule({ lastRefusal: "roles_stale", credential: { kind: "api_key", id: "k" } }),
    );
    expect(stale?.reason).toContain("key that made it follows your roles");
    expect(stale?.advice).toContain("Sign in");
    expect(stale?.reason).toContain("has not seen you signed in lately");
    const named = noticeOf(
      schedule({ lastRefusal: "roles_stale", credential: { kind: "person" } }),
      168,
    );
    expect(named?.reason).toContain("has not seen you signed in for 7 days");
    expect(
      noticeOf(schedule({ lastRefusal: "roles_stale", credential: { kind: "person" } }), 36)
        ?.reason,
    ).toContain("for 36 hours");
    expect(noticeOf(schedule({ lastRefusal: "allowance" }))).toMatchObject({ tone: "skipped" });
    // a refusal older than the last firing was answered by it
    expect(
      noticeOf(
        schedule({
          lastRefusal: "blocked",
          lastRefusalAt: "2026-12-01T08:00:00Z",
          lastFired: "2026-12-07T08:00:00Z",
        }),
      ),
    ).toBeNull();
  });

  it("narrows to one agent", () => {
    const items = [schedule(), schedule({ id: "s-bbbbbbbbbbbb", agent: "reviewer" })];
    expect(forAgent(items, "")).toHaveLength(2);
    expect(forAgent(items, "reviewer").map((s) => s.id)).toEqual(["s-bbbbbbbbbbbb"]);
  });
});

describe("the origin of a message", () => {
  it("knows `schedule` and no other word", () => {
    expect(parseOrigin("schedule")).toBe("schedule");
    for (const other of ["agui", "mcp", "", undefined, null, 1]) {
      expect(parseOrigin(other)).toBeUndefined();
    }
  });

  it("reaches the transcript message as `custom.origin`, and only when there is one", () => {
    const custom = (m: ReturnType<typeof userMessage>) =>
      typeof m === "string" ? undefined : m.metadata?.custom;
    const sent = userMessage({ id: "m1", text: "go", origin: "schedule" }, false);
    expect(custom(sent)).toMatchObject({ origin: "schedule" });
    const typed = userMessage({ id: "m2", text: "go" }, false);
    expect(custom(typed)).not.toHaveProperty("origin");
  });
});
