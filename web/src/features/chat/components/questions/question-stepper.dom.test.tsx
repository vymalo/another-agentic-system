// @vitest-environment jsdom
import type { AddressInfo } from "node:net";
import {
  cleanup,
  configure,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { uuidv7 } from "@/lib/uuid";
import { overRpc } from "../../../../../mock/rpc-client";
import { createMockServer } from "../../../../../mock/server";

/*
 * The stepper of `questions/v1`, through the whole app against the mock orchestrator: the `questions` script asks a set
 * with a question of every kind, and the person answers it a step at a time (docs/api/questions-v1.md).
 */

const router = { push: vi.fn() };
vi.mock("next/navigation", () => ({ useRouter: () => router, usePathname: () => "/" }));

let ChatShell: typeof import("../chat-shell").ChatShell;

const server = createMockServer({ stepMs: 5, keepaliveMs: 1000 });
let base = "";
const realFetch = globalThis.fetch;
const mockFetch = overRpc(realFetch);
const RealRequest = globalThis.Request;

beforeAll(async () => {
  configure({ asyncUtilTimeout: 15_000 });
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  Element.prototype.scrollTo = () => {};
  Element.prototype.scrollIntoView = () => {};
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  // nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  const abs = (input: unknown) =>
    typeof input === "string" && input.startsWith("/") ? base + input : input;
  globalThis.Request = class extends RealRequest {
    constructor(input: RequestInfo | URL, init?: RequestInit) {
      super(abs(input) as RequestInfo, init);
    }
  } as typeof Request;
  globalThis.fetch = ((input: RequestInfo | URL, init?: RequestInit) =>
    realFetch(abs(input) as RequestInfo, init)) as typeof fetch;
  ({ ChatShell } = await import("../chat-shell"));
});
afterAll(async () => {
  globalThis.fetch = realFetch;
  globalThis.Request = RealRequest;
  server.closeAllConnections();
  await new Promise<void>((r) => server.close(() => r()));
});
beforeEach(() => {
  Object.defineProperty(window, "innerWidth", { value: 1440, configurable: true, writable: true });
  window.localStorage.clear();
});
afterEach(cleanup);

async function makeThread(text: string): Promise<string> {
  const threadId = uuidv7();
  const res = await mockFetch(`${base}/agui/agents/adam`, {
    method: "POST",
    headers: { "Content-Type": "application/json", Accept: "text/event-stream" },
    body: JSON.stringify({
      threadId,
      runId: "run-1",
      messages: [{ id: "m-1", role: "user", content: text }],
    }),
  });
  await res.text();
  return threadId;
}

const open = async (text: string) => {
  const threadId = await makeThread(text);
  render(
    <TooltipProvider>
      <ChatShell threadId={threadId} />
    </TooltipProvider>,
  );
  await screen.findByRole("region", { name: "Questions from the agent" });
  // the thread's agent is known once the list of agents is: an answer sent before it is "Choose an agent first"
  await screen.findByRole("button", { name: /^Agent:/ });
  return threadId;
};

const stepper = () => screen.getByRole("region", { name: "Questions from the agent" });
const prompt = () => within(stepper()).getByRole("heading", { level: 3 }).textContent;
const press = (name: string | RegExp) =>
  fireEvent.click(within(stepper()).getByRole("button", { name }));
const input = (name: string) =>
  within(stepper()).getByLabelText<HTMLInputElement>(name, { selector: "input" });
const radio = (name: RegExp) => within(stepper()).getByRole<HTMLInputElement>("radio", { name });
const stateBadge = () => screen.getByRole("status", { name: /^Thread state:/ });

/** The five steps of the script that need an answer, up to the review. */
async function answerAll() {
  fireEvent.click(within(stepper()).getByRole("radio", { name: /Hotel Framotel/ }));
  press("Next");
  await waitFor(() => expect(prompt()).toContain("What should the team do?"));
  fireEvent.click(within(stepper()).getByRole("checkbox", { name: /Beach clean-up/ }));
  press("Next");
  await waitFor(() => expect(prompt()).toBe("Which day?"));
  fireEvent.change(input("Which day?"), { target: { value: "2026-11-20" } });
  press("Next");
  await waitFor(() => expect(prompt()).toBe("Budget per person"));
  fireEvent.change(input("Budget per person"), { target: { value: "45000" } });
  press("Next");
  await waitFor(() => expect(prompt()).toContain("Anything I should know?"));
  press("Skip");
  await waitFor(() => expect(prompt()).toContain("The guest list"));
  // the thread holds no file of the kind asked for: the question says so and is skipped
  expect(stepper().textContent).toContain("This thread holds no file of the kind asked for");
  press("Skip");
  await waitFor(() => expect(prompt()).toBe("Review your answers"));
}

describe("the stepper of a question set", () => {
  it("shows one question at a time, from the set, with where the person is", async () => {
    await open("questions plan the offsite");
    expect(stepper().textContent).toContain("Before I book the offsite");
    expect(prompt()).toBe("Which venue?");
    expect(within(stepper()).getByRole("progressbar").getAttribute("aria-valuetext")).toBe(
      "Question 1 of 6",
    );
    // the recommended option is chosen at first, and marked in words
    expect(radio(/Ilomba Lodge/).checked).toBe(true);
    expect(stepper().textContent).toContain("Recommended");
    expect(within(stepper()).queryByRole("button", { name: "Back" })).toBeNull();
    // the box of the agent's own set is not an answer: the stepper is
    expect((screen.getByLabelText("Message") as HTMLTextAreaElement).disabled).toBe(true);
  });

  it("holds the person on a question that needs an answer, and says what is missing", async () => {
    await open("questions plan the offsite");
    press("Next");
    await waitFor(() => expect(prompt()).toContain("What should the team do?"));
    press("Skip");
    await waitFor(() => expect(prompt()).toBe("Which day?"));
    press("Next");
    expect((await within(stepper()).findByRole("alert")).textContent).toBe(
      "This question needs an answer.",
    );
    expect(prompt()).toBe("Which day?");
    fireEvent.change(input("Which day?"), { target: { value: "2026-12-30" } });
    press("Next");
    expect((await within(stepper()).findByRole("alert")).textContent).toBe(
      "The latest day is 2026-11-27.",
    );
  });

  it("goes back with the answer kept", async () => {
    await open("questions plan the offsite");
    fireEvent.click(within(stepper()).getByRole("radio", { name: /Hotel Framotel/ }));
    press("Next");
    await waitFor(() => expect(prompt()).toContain("What should the team do?"));
    press("Back");
    await waitFor(() => expect(prompt()).toBe("Which venue?"));
    expect(radio(/Hotel Framotel/).checked).toBe(true);
  });

  it("reviews the answers, and sends them as {askId, answers} when the person submits", async () => {
    await open("questions plan the offsite");
    await answerAll();
    expect(stepper().textContent).toContain("Hotel Framotel");
    expect(stepper().textContent).toContain("45000 EUR");
    press("Submit answers");
    await waitFor(() => expect(stateBadge().textContent).toBe("Done"));
    const log = screen.getByRole("log", { name: "Conversation" });
    await waitFor(() =>
      expect(log.textContent).toContain(
        "answered: venue=Hotel Framotel activities=Beach clean-up day=2026-11-20 budget=45000",
      ),
    );
    expect(screen.queryByRole("region", { name: "Questions from the agent" })).toBeNull();
  });

  it("sends Not now as {askId, skipped: true}", async () => {
    await open("questions plan the offsite");
    press("Not now");
    await waitFor(() => expect(stateBadge().textContent).toBe("Done"));
    const log = screen.getByRole("log", { name: "Conversation" });
    await waitFor(() => expect(log.textContent).toContain("answered: skipped"));
  });

  it("shows a refusal of the orchestrator on the question it names, and sends again once it is fixed", async () => {
    const threadId = await open("questions plan the offsite");
    await answerAll();
    await realFetch(
      `${base}/__mock/refuse-next-answer?thread=${threadId}&code=above_max&question=budget&detail=${encodeURIComponent("Above the most, 150 000")}`,
      { method: "POST" },
    );
    press("Submit answers");
    await waitFor(() => expect(prompt()).toBe("Budget per person"));
    expect((await within(stepper()).findByRole("alert")).textContent).toBe(
      "Above the most, 150 000",
    );
    // the answers are kept, and the person can fix and send again
    expect(input("Budget per person").value).toBe("45000");
    fireEvent.change(input("Budget per person"), { target: { value: "50000" } });
    expect(within(stepper()).queryByRole("alert")).toBeNull();
    press("Next");
    await waitFor(() => expect(prompt()).toContain("Anything I should know?"));
    press("Next");
    await waitFor(() => expect(prompt()).toContain("The guest list"));
    press("Review");
    await waitFor(() => expect(prompt()).toBe("Review your answers"));
    press("Submit answers");
    await waitFor(() => expect(stateBadge().textContent).toBe("Done"));
  });

  it("draws a wait with no set as one text question, which Submit answer sends as the words", async () => {
    await open("ask pick a branch");
    expect(prompt()).toBe("Your answer");
    // the agent's words are in the conversation once, not again in the stepper
    expect(stepper().textContent).not.toContain("Which branch?");
    // a single question has no progress and no review, and Not now is still there
    expect(within(stepper()).queryByRole("progressbar")).toBeNull();
    expect(within(stepper()).queryByRole("button", { name: "Next" })).toBeNull();
    expect(within(stepper()).getByRole("button", { name: "Not now" })).toBeTruthy();
    // the box answers it as well, as it always did
    expect((screen.getByLabelText("Message") as HTMLTextAreaElement).disabled).toBe(false);
    fireEvent.change(within(stepper()).getByRole("textbox", { name: "Your answer" }), {
      target: { value: "main" },
    });
    press("Submit answer");
    await waitFor(() => expect(stateBadge().textContent).toBe("Done"));
    const log = screen.getByRole("log", { name: "Conversation" });
    await waitFor(() => expect(log.textContent).toContain("answered: main"));
  });
});
