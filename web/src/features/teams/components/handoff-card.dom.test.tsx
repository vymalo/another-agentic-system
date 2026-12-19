// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ThreadViewProvider } from "@/features/chat/components/thread-view";
import type { HandoffCard, TeamCard } from "../lib/cards";

const api = vi.hoisted(() => ({ decideHandoff: vi.fn(), decideCheckpoint: vi.fn() }));
vi.mock("@/lib/api/client", async () => ({
  ...(await vi.importActual<typeof import("@/lib/api/client")>("@/lib/api/client")),
  api,
}));

import { HandoffCardView } from "./handoff-card";

const THREAD = "22222222-2222-4222-8222-222222222222";
const NOW = Date.parse("2026-12-14T10:00:00Z");

const content = (over: Record<string, unknown> = {}) => ({
  proposal: 1,
  from: "lead",
  to: ["coder-a", "coder-b"],
  note: "take the parser and the cli, then report <b>done</b>",
  state: "pending",
  autoAfter: 30,
  expiresAfter: 1800,
  at: "2026-12-14T10:00:00Z",
  card: "handoff-1",
  home: true,
  ...over,
});

const ok = { response: { ok: true, status: 200 }, data: {} };
const refused = (status: number, error: object) => ({
  response: { ok: false, status },
  error: { status, ...error },
});

function view(data: unknown, live?: HandoffCard, mayAnswer = true, team?: TeamCard) {
  return render(
    <ThreadViewProvider
      value={{
        state: "blocked",
        waiting: true,
        agentId: "adam",
        threadId: THREAD,
        mayAnswer,
        ...(team ? { team } : {}),
        ...(live ? { handoffs: new Map([["handoff-1", live]]) } : {}),
      }}
    >
      <HandoffCardView data={data} />
    </ThreadViewProvider>,
  );
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date", "setInterval", "clearInterval"] });
  vi.setSystemTime(NOW);
  api.decideHandoff.mockReset().mockResolvedValue(ok);
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("the hand-off card", () => {
  it("says who hands off to whom and shows the note as text, never as markup", () => {
    const { container } = view(content());
    expect(
      screen.getByRole("article", { name: /@lead hands off to @coder-a, @coder-b/ }),
    ).toBeTruthy();
    const note = container.querySelector('[data-slot="handoff-note"]');
    expect(note?.textContent).toBe("take the parser and the cli, then report <b>done</b>");
    expect(container.querySelector("b")).toBeNull();
    expect(container.querySelector("a")).toBeNull();
  });

  it("cuts a long note and shows all of it on request", () => {
    const long = `${"word ".repeat(200)}end`;
    const { container } = view(content({ note: long }));
    const note = () => container.querySelector('[data-slot="handoff-note"]')?.textContent ?? "";
    expect(note().endsWith("…")).toBe(true);
    const more = screen.getByRole("button", { name: "Show all" });
    expect(more.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(more);
    expect(note()).toBe(long);
    expect(screen.getByRole("button", { name: "Show less" }).getAttribute("aria-expanded")).toBe(
      "true",
    );
  });

  it("counts both timers down from the instant the card says", () => {
    const { container } = view(content());
    const timers = container.querySelector('[data-slot="handoff-timers"]');
    expect(timers?.textContent).toContain("Goes on by itself in 30 s");
    expect(timers?.textContent).toContain("Expires in 30 min");
    vi.setSystemTime(NOW + 11_000);
    act(() => vi.advanceTimersByTime(1000));
    expect(container.querySelector('[data-slot="handoff-timers"]')?.textContent).toContain(
      "in 18 s",
    );
    vi.setSystemTime(NOW + 40_000);
    act(() => vi.advanceTimersByTime(1000));
    expect(container.querySelector('[data-slot="handoff-timers"]')?.textContent).toContain(
      "Goes on by itself any moment",
    );
  });

  it("counts from the proposal, not from the card of a later state", () => {
    const live = {
      proposal: 1,
      from: "lead",
      to: ["coder-a"],
      state: "pending",
      expiresAfter: 100,
      at: "2026-12-14T10:00:50Z",
      proposedAt: "2026-12-14T10:00:00Z",
    } as HandoffCard;
    vi.setSystemTime(NOW + 60_000);
    const { container } = view(content(), live);
    expect(container.querySelector('[data-slot="countdown"]')?.textContent).toBe("Expires in 40 s");
  });

  it("approves, and stops, through decideHandoff and nothing else", async () => {
    view(content());
    fireEvent.click(screen.getByRole("button", { name: "Approve" }));
    await waitFor(() =>
      expect(api.decideHandoff).toHaveBeenCalledWith({
        threadId: THREAD,
        proposal: 1,
        body: { decision: "approve" },
      }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    await waitFor(() =>
      expect(api.decideHandoff).toHaveBeenLastCalledWith({
        threadId: THREAD,
        proposal: 1,
        body: { decision: "stop" },
      }),
    );
  });

  it("edits the note, which starts as the member's, and sends the edit", async () => {
    view(content());
    fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    const box = screen.getByLabelText("The note the members are given") as HTMLTextAreaElement;
    expect(box.value).toBe("take the parser and the cli, then report <b>done</b>");
    fireEvent.change(box, { target: { value: "only the parser" } });
    fireEvent.click(screen.getByRole("button", { name: "Send edited note" }));
    await waitFor(() =>
      expect(api.decideHandoff).toHaveBeenCalledWith({
        threadId: THREAD,
        proposal: 1,
        body: { decision: "edit", note: "only the parser" },
      }),
    );
  });

  it("will not send a blank note or one over 8 KiB, and says why", () => {
    view(content());
    fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    const box = screen.getByLabelText("The note the members are given");
    const send = screen.getByRole("button", { name: "Send edited note" }) as HTMLButtonElement;
    fireEvent.change(box, { target: { value: "   " } });
    expect(send.disabled).toBe(true);
    fireEvent.change(box, { target: { value: "é".repeat(5000) } });
    expect(send.disabled).toBe(true);
    expect(screen.getByText(/10000 bytes: 8 KiB at most/)).toBeTruthy();
    expect(box.getAttribute("aria-invalid")).toBe("true");
    expect(api.decideHandoff).not.toHaveBeenCalled();
  });

  it("redirects to the members named, each once", async () => {
    view(content());
    fireEvent.click(screen.getByRole("button", { name: "Redirect" }));
    const names = screen.getByLabelText("Send it to these members instead");
    const send = screen.getByRole("button", { name: "Redirect" }) as HTMLButtonElement;
    fireEvent.change(names, { target: { value: "reviewer, reviewer" } });
    expect(send.disabled).toBe(true);
    fireEvent.change(names, { target: { value: "@reviewer, writer" } });
    expect(send.disabled).toBe(false);
    fireEvent.click(send);
    await waitFor(() =>
      expect(api.decideHandoff).toHaveBeenCalledWith({
        threadId: THREAD,
        proposal: 1,
        body: { decision: "redirect", to: ["reviewer", "writer"] },
      }),
    );
  });

  it("says in words why an answer was refused, and keeps the buttons", async () => {
    api.decideHandoff.mockResolvedValue(refused(409, { code: "stale_handoff" }));
    view(content());
    fireEvent.click(screen.getByRole("button", { name: "Approve" }));
    expect((await screen.findByRole("alert")).textContent).toMatch(/answered this first/);
    expect(screen.getByRole("button", { name: "Approve" })).toBeTruthy();
  });

  it("says in words that a redirect to a stranger was refused (bad_redirect), in the typed fallback", async () => {
    api.decideHandoff.mockResolvedValue(refused(422, { code: "bad_redirect" }));
    view(content());
    fireEvent.click(screen.getByRole("button", { name: "Redirect" }));
    fireEvent.change(screen.getByLabelText("Send it to these members instead"), {
      target: { value: "stranger" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Redirect" }));
    expect((await screen.findByRole("alert")).textContent).toMatch(/members of the team/);
    expect(api.decideHandoff).toHaveBeenCalledTimes(1);
    // the form stays open so the person can correct it
    expect(screen.getByLabelText("Send it to these members instead")).toBeTruthy();
  });

  it("says the same when a picked member of a stale team card is refused", async () => {
    api.decideHandoff.mockResolvedValue(refused(422, { code: "bad_redirect" }));
    view(content(), undefined, true, {
      members: [
        { name: "lead", agent: "a", role: "" },
        { name: "gone", agent: "b", role: "" },
      ],
    });
    fireEvent.click(screen.getByRole("button", { name: "Redirect" }));
    fireEvent.click(screen.getByRole("checkbox", { name: /@gone/ }));
    fireEvent.click(screen.getByRole("button", { name: "Redirect" }));
    expect((await screen.findByRole("alert")).textContent).toMatch(/members of the team/);
  });

  it("holds the buttons while an answer is on its way, and sends one answer", async () => {
    let finish: (v: unknown) => void = () => {};
    api.decideHandoff.mockReturnValue(new Promise((r) => (finish = r)));
    view(content());
    const approve = screen.getByRole("button", { name: "Approve" }) as HTMLButtonElement;
    fireEvent.click(approve);
    fireEvent.click(approve);
    await waitFor(() => expect(approve.disabled).toBe(true));
    expect(api.decideHandoff).toHaveBeenCalledTimes(1);
    finish(ok);
    await waitFor(() => expect(approve.disabled).toBe(false));
  });

  it("says how an answered hand-off ended, with no button and no countdown", () => {
    const live = { ...content({ state: "approved" }), at: "2026-12-14T10:01:00Z" };
    const { container } = view(content(), live as never);
    expect(container.querySelector('[data-slot="handoff-outcome"]')?.textContent).toBe(
      "You approved the hand-off to @coder-a, @coder-b",
    );
    expect(screen.queryByRole("button", { name: "Approve" })).toBeNull();
    expect(container.querySelector('[data-slot="countdown"]')).toBeNull();
  });

  it("says a timer's decision as the timer's", () => {
    const { container } = view(content({ state: "expired" }));
    expect(container.querySelector('[data-slot="handoff-outcome"]')?.textContent).toMatch(
      /expired/,
    );
  });

  it("is inert for a reader of a shared thread: no button, and it says whose it is", () => {
    const { container } = view(content(), undefined, false);
    expect(screen.queryByRole("button", { name: "Approve" })).toBeNull();
    expect(container.querySelector('[data-slot="handoff-inert"]')).not.toBeNull();
  });

  it("draws nothing outside its home run, nor for a card of a bad shape", () => {
    expect(view(content({ home: false })).container.innerHTML).toBe("");
    cleanup();
    expect(view(content({ state: "weird" })).container.innerHTML).toBe("");
  });

  describe("the member picker (the `vymalo.team` card)", () => {
    const team: TeamCard = {
      lead: "lead",
      members: [
        { name: "lead", agent: "a-lead", role: "plans" },
        { name: "reviewer", agent: "a-rev", role: "checks <i>everything</i>" },
        { name: "writer", agent: "a-wri", role: "" },
      ],
    };

    it("lists the members but the proposer, as labelled checkboxes, and sends the ones ticked", async () => {
      const { container } = view(content(), undefined, true, team);
      fireEvent.click(screen.getByRole("button", { name: "Redirect" }));
      expect(screen.getByRole("group", { name: /Send it to these members instead/ })).toBeTruthy();
      expect(screen.queryByRole("textbox")).toBeNull();
      expect(screen.queryByRole("checkbox", { name: /@lead/ })).toBeNull();
      // a role is text, never markup
      expect(container.querySelector("i")).toBeNull();
      const send = screen.getByRole("button", { name: "Redirect" }) as HTMLButtonElement;
      expect(send.disabled).toBe(true);
      fireEvent.click(screen.getByRole("checkbox", { name: /@writer/ }));
      fireEvent.click(screen.getByRole("checkbox", { name: /@reviewer/ }));
      expect(send.disabled).toBe(false);
      fireEvent.click(send);
      await waitFor(() => expect(api.decideHandoff).toHaveBeenCalledTimes(1));
      expect(api.decideHandoff.mock.calls[0]?.[0]).toMatchObject({
        body: { decision: "redirect", to: ["reviewer", "writer"] },
      });
    });

    it("unticking the last member disables the button again", () => {
      view(content(), undefined, true, team);
      fireEvent.click(screen.getByRole("button", { name: "Redirect" }));
      const box = screen.getByRole("checkbox", { name: /@reviewer/ });
      fireEvent.click(box);
      fireEvent.click(box);
      expect((screen.getByRole("button", { name: "Redirect" }) as HTMLButtonElement).disabled).toBe(
        true,
      );
    });

    it("types the names when the card is not known, or lists no one else", () => {
      view(content(), undefined, true, { members: [team.members[0] as TeamCard["members"][0]] });
      fireEvent.click(screen.getByRole("button", { name: "Redirect" }));
      expect(screen.getByRole("textbox")).toBeTruthy();
    });
  });
});
