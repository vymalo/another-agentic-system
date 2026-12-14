// @vitest-environment jsdom
import { act, cleanup, configure, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { type GoldenFrame, LiveStream, sse, THREAD_ID } from "./testing";
import { mountRuntime } from "./testing-runtime";

configure({ asyncUtilTimeout: 10_000 });
afterEach(cleanup);

/*
 * A team's hand-off and checkpoint cards (ADR 0074, docs/api/agui/outbound-log-event-ag-ui-continued-2.md): the answer says
 * the same card again (`replace`) in a run of its own. The agent keeps the newest content of each card, marks the run that
 * first said it as its home (the only one that draws it) and offers the run of the answer as no turn of its own.
 */

async function play(frames: GoldenFrame[]) {
  const stream = new LiveStream();
  const mounted = mountRuntime(() => sse(stream.body));
  mounted.agent.start();
  await act(async () => {
    stream.frames(frames);
  });
  const last = frames.at(-1)?.id;
  await waitFor(() => expect(mounted.agent.getSnapshot().lastSeq).toBe(last));
  for (let i = 0; i < 10; i++)
    await act(async () => {
      await new Promise((r) => setTimeout(r, 80));
    });
  return mounted;
}

const run = (
  n: number,
  end: "interrupt" | "success",
  id: number,
  body: GoldenFrame[],
): GoldenFrame[] => [
  { event: { type: "RUN_STARTED", threadId: THREAD_ID, runId: `run-${n}` } },
  ...body,
  {
    id,
    event: {
      type: "RUN_FINISHED",
      threadId: THREAD_ID,
      runId: `run-${n}`,
      outcome:
        end === "interrupt"
          ? {
              type: "interrupt",
              interrupts: [{ id: `int-${id}`, reason: "handoff", message: "m" }],
            }
          : { type: "success" },
    },
  },
];
const card = (
  activityType: string,
  messageId: string,
  content: Record<string, unknown>,
): GoldenFrame => ({
  event: {
    type: "ACTIVITY_SNAPSHOT",
    messageId,
    activityType,
    replace: true,
    content,
    metadata: { "vymalo.actor": { type: "agent", name: "adam" } },
  },
});
const user: GoldenFrame[] = [
  { event: { type: "TEXT_MESSAGE_START", messageId: "evt-1", role: "user" } },
  { event: { type: "TEXT_MESSAGE_CONTENT", messageId: "evt-1", delta: "build it" } },
  { event: { type: "TEXT_MESSAGE_END", messageId: "evt-1" }, id: 1 },
];
const handoff = (state: string, at: string, extra: Record<string, unknown> = {}) =>
  card("vymalo.handoff", "handoff-1", {
    proposal: 1,
    from: "lead",
    to: ["coder-a"],
    note: "go",
    state,
    expiresAfter: 1800,
    at,
    ...extra,
  });

type Part = { type: string; name?: string; data?: Record<string, unknown> };
const parts = (messages: readonly { content: unknown }[], type: string) =>
  messages.flatMap((m) =>
    (m.content as readonly Part[]).filter(
      (p) => p.type === "data" && p.name === `agui-activity/${type}`,
    ),
  );

describe("a team's hand-off card, in the agent", () => {
  it("keeps the newest state, the start of the countdown, and draws the card in its first run only", async () => {
    const frames = [
      ...run(1, "interrupt", 2, [...user, handoff("pending", "2026-12-14T10:00:00Z")]),
      ...run(2, "success", 3, [
        handoff("approved", "2026-12-14T10:07:00Z", { decision: { kind: "approve" } }),
      ]),
    ];
    const { agent, messages } = await play(frames);
    const kept = agent.getSnapshot().handoffs.get("handoff-1");
    expect(kept).toMatchObject({
      state: "approved",
      at: "2026-12-14T10:07:00Z",
      proposedAt: "2026-12-14T10:00:00Z",
    });
    expect(parts(messages(), "vymalo.handoff").map((p) => p.data?.home)).toEqual([true]);
    agent.stop();
  });

  it("holds a card that is still pending as pending", async () => {
    const { agent } = await play(
      run(1, "interrupt", 2, [...user, handoff("pending", "2026-12-14T10:00:00Z")]),
    );
    expect(agent.getSnapshot().handoffs.get("handoff-1")).toMatchObject({ state: "pending" });
    agent.stop();
  });

  it("ignores a card of a bad shape", async () => {
    const { agent, messages } = await play(
      run(1, "success", 2, [...user, handoff("weird", "2026-12-14T10:00:00Z")]),
    );
    expect(agent.getSnapshot().handoffs.size).toBe(0);
    expect(parts(messages(), "vymalo.handoff").every((p) => p.data?.home !== false)).toBe(true);
    agent.stop();
  });
});

describe("a team's checkpoint card, in the agent", () => {
  const checkpoint = (state: string) =>
    card("vymalo.checkpoint", "checkpoint-1", {
      checkpoint: 1,
      member: "reviewer",
      reason: "look",
      state,
      at: "2026-12-14T10:00:00Z",
    });
  it("keeps the newest state and draws the card once", async () => {
    const frames = [
      ...run(1, "interrupt", 2, [...user, checkpoint("pending")]),
      ...run(2, "success", 3, [checkpoint("continued")]),
    ];
    const { agent, messages } = await play(frames);
    expect(agent.getSnapshot().checkpoints.get("checkpoint-1")).toMatchObject({
      state: "continued",
    });
    expect(parts(messages(), "vymalo.checkpoint")).toHaveLength(1);
    agent.stop();
  });
});
