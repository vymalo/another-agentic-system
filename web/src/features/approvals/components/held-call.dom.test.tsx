// @vitest-environment jsdom
import { act, cleanup, configure, fireEvent, screen, waitFor } from "@testing-library/react";
import { useSyncExternalStore } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { Composer } from "@/features/chat/components/composer";
import { ThreadViewProvider } from "@/features/chat/components/thread-view";
import { type GoldenFrame, LiveStream, sse, THREAD_ID } from "@/features/chat/lib/agui/testing";
import { mountRuntime } from "@/features/chat/lib/agui/testing-runtime";
import type { ThreadAgent } from "@/features/chat/lib/agui/thread-agent";

const answerApproval = vi.hoisted(() => vi.fn());
vi.mock("@/lib/api/client", async () => {
  const actual = await vi.importActual<typeof import("@/lib/api/client")>("@/lib/api/client");
  return { ...actual, api: { ...actual.api, answerApproval } };
});

configure({ asyncUtilTimeout: 10_000 });
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};
beforeEach(() => {
  answerApproval.mockReset().mockResolvedValue({ response: { ok: true, status: 200 }, data: {} });
});
afterEach(cleanup);

const start = (runId: string): GoldenFrame => ({
  event: { type: "RUN_STARTED", threadId: THREAD_ID, runId },
});
const snapshot = (state: string): GoldenFrame => ({
  event: { type: "STATE_SNAPSHOT", snapshot: { thread: { id: THREAD_ID, state } } },
});
const asks = (over: Record<string, unknown> = {}): GoldenFrame[] => [
  start("run-1"),
  { event: { type: "TEXT_MESSAGE_START", messageId: "evt-1", role: "user" } },
  { event: { type: "TEXT_MESSAGE_CONTENT", messageId: "evt-1", delta: "write to Ann" } },
  { event: { type: "TEXT_MESSAGE_END", messageId: "evt-1" }, id: 1 },
  {
    event: {
      type: "CUSTOM",
      name: "vymalo.approval",
      value: {
        callId: "c1",
        tool: "send_mail",
        question: "Send <b>it</b>?",
        arguments: { to: "ann@example.com" },
        argumentsCut: false,
        ...over,
      },
    },
    id: 2,
  },
  snapshot("blocked"),
  {
    event: {
      type: "RUN_FINISHED",
      threadId: THREAD_ID,
      runId: "run-1",
      outcome: {
        type: "interrupt",
        interrupts: [{ id: "int-3", reason: "input_required", message: "Send <b>it</b>?" }],
      },
    },
    id: 3,
  },
];

const sent: { text: string; how: string }[] = [];
function Page({ agent }: { agent: ThreadAgent }) {
  const s = useSyncExternalStore(agent.onChange, agent.getSnapshot, agent.getSnapshot);
  return (
    <TooltipProvider>
      <ThreadViewProvider
        value={{
          state: s.state,
          waiting: s.waiting,
          agentId: "adam",
          threadId: THREAD_ID,
          approval: s.approval,
        }}
      >
        <Composer
          state={s.state}
          isNew={false}
          sendError={null}
          onCancel={() => {}}
          sending={{
            send: async (text, how) => void sent.push({ text, how }),
            onFailed: () => {},
            agent: "Adam",
            steers: true,
            ready: !s.replaying,
          }}
        />
      </ThreadViewProvider>
    </TooltipProvider>
  );
}

async function page(frames: GoldenFrame[]) {
  sent.length = 0;
  const stream = new LiveStream();
  const mounted = mountRuntime(
    () => sse(stream.body),
    {},
    (agent: ThreadAgent) => <Page agent={agent} />,
  );
  mounted.agent.start();
  const say = async (more: GoldenFrame[]) => {
    await act(async () => stream.frames(more));
    const last = more.at(-1)?.id;
    await waitFor(() => expect(mounted.agent.getSnapshot().lastSeq).toBe(last));
    await waitFor(() => expect(mounted.agent.getSnapshot().replaying).toBe(false));
  };
  await say(frames);
  return { ...mounted, say };
}

const answered: GoldenFrame[] = [
  start("run-2"),
  {
    event: {
      type: "CUSTOM",
      name: "vymalo.approvalAnswered",
      value: { callId: "c1", decision: { type: "allow" }, by: "person" },
    },
    id: 4,
  },
];
const allow = () => screen.getByRole("button", { name: "Allow" }) as HTMLButtonElement;

describe("a tool call the agent holds", () => {
  it("is a card with what runs as text, Allow answers it by its id, and the stream takes it away", async () => {
    const { say } = await page(asks());
    const card = await screen.findByRole("article", { name: "The agent wants to use send_mail" });
    expect(card.textContent).toContain("Send <b>it</b>?");
    expect(card.textContent).toContain("ann@example.com");
    expect(card.querySelector("b")).toBeNull();
    // the wait is the card's: no question to answer in words beside it
    expect(document.querySelector('[data-slot="question-stepper"]')).toBeNull();
    fireEvent.click(allow());
    await waitFor(() =>
      expect(answerApproval).toHaveBeenCalledWith({
        threadId: THREAD_ID,
        callId: "c1",
        body: { decision: "allow" },
      }),
    );
    // on this device or another, the card goes when the log says so
    expect(screen.getByRole("article")).toBeTruthy();
    await say(answered);
    await waitFor(() => expect(screen.queryByRole("article")).toBeNull());
  });

  it("is never allowed when its arguments were cut", async () => {
    await page(asks({ argumentsCut: true }));
    await screen.findByRole("article");
    expect(allow().disabled).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await waitFor(() =>
      expect(answerApproval.mock.calls[0]?.[0].body).toEqual({ decision: "refuse" }),
    );
  });

  it("is refused by a message, which then goes to the agent, whatever its words", async () => {
    await page(asks());
    await screen.findByRole("article");
    const box = screen.getByLabelText("Message");
    fireEvent.change(box, { target: { value: "yes" } });
    fireEvent.submit(box.closest("form") as HTMLFormElement);
    await waitFor(() => expect(sent).toEqual([{ text: "yes", how: "steer" }]));
    expect(answerApproval.mock.calls.map((c) => c[0].body.decision)).toEqual(["refuse"]);
  });

  it("keeps the words when the refusal did not go", async () => {
    answerApproval.mockResolvedValue({
      response: { ok: false, status: 503 },
      error: { status: 503, detail: "Try later." },
    });
    await page(asks());
    await screen.findByRole("article");
    const box = screen.getByLabelText("Message") as HTMLTextAreaElement;
    fireEvent.change(box, { target: { value: "to Bob" } });
    fireEvent.submit(box.closest("form") as HTMLFormElement);
    expect((await screen.findByRole("alert")).textContent).toContain("Try later.");
    expect(sent).toEqual([]);
    expect(box.value).toBe("to Bob");
  });
});
