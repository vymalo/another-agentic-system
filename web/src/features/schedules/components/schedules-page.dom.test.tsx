// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ApiAgent, ApiSchedule } from "@/lib/api/types";

/*
 * `/schedules` (issue #414): a person's schedules. The server enforces everything; the page lists them, narrows them to
 * one agent, creates one (a cron with a zone, or one instant), shows each refusal's words next to its field (`at` of
 * the 422 names it), links a schedule to its thread, and deletes only after a confirmation.
 */
const client = vi.hoisted(() => ({ GET: vi.fn(), POST: vi.fn(), PATCH: vi.fn(), DELETE: vi.fn() }));
vi.mock("@/lib/api/client", async () => ({
  ...(await vi.importActual<typeof import("@/lib/api/client")>("@/lib/api/client")),
  api: (await import("../../../../mock/rpc-legacy-api")).legacyApi(client),
}));
const agents = vi.hoisted(() => ({ list: [] as ApiAgent[] }));
vi.mock("@/features/agents/hooks/use-agents", () => ({
  useAgents: () => ({
    agents: agents.list,
    loading: false,
    error: null,
    registry: { unreachable: [] },
    retry: () => {},
  }),
}));
vi.mock("@/features/session/components/account-menu", () => ({ SCHEDULES_LABEL: "My schedules" }));

import { SchedulesPage } from "./schedules-page";

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

const ok = (data: unknown, status = 200) => ({
  data,
  response: { status, ok: true, headers: new Headers() },
});
const refused = (status: number, error: object) => ({
  error: { status, ...error },
  response: { status, ok: false, headers: new Headers() },
});
const row = (over: Partial<ApiSchedule> = {}): ApiSchedule => ({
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
const listing = (items: ApiSchedule[], held = items.length, limit = 50) =>
  ok({ limit, held, items });

beforeEach(() => {
  agents.list = [
    { id: "coder", name: "Coder" },
    { id: "reviewer", name: "Reviewer" },
  ];
  client.GET.mockReset().mockResolvedValue(listing([row()]));
  client.POST.mockReset();
  client.DELETE.mockReset();
});
afterEach(cleanup);

const typeInto = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });

describe("SchedulesPage, state and reason", () => {
  it("says Stopped with the reason and no next time, and Held with what to do", async () => {
    client.GET.mockResolvedValue(
      listing([
        row({
          id: "s-stoppedxxxxx",
          state: "stopped",
          stoppedReason: "key_gone",
          stoppedAt: "2026-12-06T08:00:00Z",
          nextDue: undefined,
        }),
        row({
          id: "s-heldxxxxxxxx",
          lastRefusal: "blocked",
          lastRefusalAt: "2026-12-07T08:00:00Z",
        }),
        row({ id: "s-pausedxxxxxx", pausedByBlock: true }),
      ]),
    );
    render(<SchedulesPage />);
    const notes = await screen.findAllByRole("note");
    expect(notes).toHaveLength(3);
    expect(notes[2]?.textContent).toMatch(/^Held\. Your account is paused, so it sends nothing/);
    expect(notes[0]?.textContent).toMatch(/^Stopped\. The API key that made it was revoked\./);
    expect(notes[0]?.textContent).toContain("Delete it");
    expect(notes[1]?.textContent).toMatch(/^Held\. Your account was paused/);
    expect(notes[1]?.textContent).toContain("not sent late");
    expect(screen.getByText("Never: it is stopped")).toBeTruthy();
  });
});

describe("SchedulesPage, the stale-sign-in note", () => {
  const held = row({
    lastRefusal: "roles_stale",
    lastRefusalAt: "2026-12-07T08:00:00Z",
  });

  it("names the limit that the API keys list serves", async () => {
    client.GET.mockImplementation(async (path: string) =>
      path.includes("keys") ? ok({ keys: [], followRolesMaxAgeHours: 168 }) : listing([held]),
    );
    render(<SchedulesPage />);
    const note = await screen.findByRole("note");
    await waitFor(() =>
      expect(note.textContent).toContain("has not seen you signed in for 7 days"),
    );
  });

  it("names no number when the limit is not served", async () => {
    client.GET.mockImplementation(async (path: string) =>
      path.includes("keys") ? refused(404, {}) : listing([held]),
    );
    render(<SchedulesPage />);
    const note = await screen.findByRole("note");
    expect(note.textContent).toContain("has not seen you signed in lately");
  });
});

describe("SchedulesPage", () => {
  it("lists the schedules with how many of how many, the agent's name and the timetable", async () => {
    render(<SchedulesPage />);
    expect(screen.getByRole("heading", { level: 1, name: "My schedules" })).toBeTruthy();
    expect(await screen.findByRole("heading", { level: 3, name: "Coder" })).toBeTruthy();
    expect(screen.getByRole("heading", { level: 2, name: /Your schedules/ }).textContent).toContain(
      "1 of 50",
    );
    const li = document.querySelector('[data-slot="schedule-row"]') as HTMLElement;
    expect(within(li).getByText("summarise the news")).toBeTruthy();
    expect(li.querySelector('[data-slot="timetable"]')?.textContent).toBe(
      "0 9 * * mon (Europe/Paris)",
    );
    expect(li.querySelector('[data-slot="next"]')?.textContent).toContain("7 Dec 2026");
    // the form is behind a button once there is a schedule
    expect(screen.queryByLabelText("Cron expression")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Add a schedule" }));
    expect(screen.getByLabelText("Cron expression")).toBeTruthy();
  });

  it("links a schedule to its thread once the first firing made one, and says so before", async () => {
    client.GET.mockResolvedValue(
      listing([
        row({ threadId: "t-1", lastFired: "2026-12-07T08:00:00Z" }),
        row({ id: "s-bbbbbbbbbbbb" }),
      ]),
    );
    render(<SchedulesPage />);
    await screen.findAllByRole("heading", { level: 3, name: "Coder" });
    const link = screen.getByRole("link", { name: /Open chat/ });
    expect(link.getAttribute("href")).toBe("/threads/t-1");
    expect(screen.getByText(/Last sent/)).toBeTruthy();
    expect(screen.getAllByText(/No chat yet/)).toHaveLength(1);
  });

  it("says a spent `at` is done", async () => {
    const { nextDue: _gone, ...spent } = row({
      timetable: { kind: "at", at: "2026-12-06T09:00:00Z" },
    });
    client.GET.mockResolvedValue(listing([spent]));
    render(<SchedulesPage />);
    await screen.findByRole("heading", { level: 3, name: "Coder" });
    expect(document.querySelector('[data-slot="next"]')?.textContent).toBe("Done, it fired once");
    expect(document.querySelector('[data-slot="timetable"]')?.textContent).toBe(
      "Once, 6 Dec 2026, 09:00 UTC",
    );
  });

  it("narrows to one agent with ?agent= and says when that agent has none", async () => {
    render(<SchedulesPage />);
    await screen.findByRole("heading", { level: 3, name: "Coder" });
    client.GET.mockResolvedValue(listing([], 1));
    fireEvent.change(screen.getByLabelText("Show agent"), {
      target: { value: "reviewer" },
    });
    expect(await screen.findByText("You have no schedules for Reviewer.")).toBeTruthy();
    const last = client.GET.mock.calls.at(-1);
    expect(last?.[0]).toBe("/api/schedules");
    expect(last?.[1]).toEqual({ params: { query: { agent: "reviewer" } } });
    // the count is the person's, over every agent
    expect(screen.getByRole("heading", { level: 2, name: /Your schedules/ }).textContent).toContain(
      "1 of 50",
    );
  });

  it("shows the form at once when there is nothing yet", async () => {
    client.GET.mockResolvedValue(listing([]));
    render(<SchedulesPage />);
    expect(await screen.findByText("You have no schedules yet.")).toBeTruthy();
    expect(screen.getByLabelText("Prompt")).toBeTruthy();
  });

  it("creates a cron schedule with its zone and reads the list again", async () => {
    client.GET.mockResolvedValue(listing([]));
    client.POST.mockResolvedValueOnce(ok(row(), 201));
    render(<SchedulesPage />);
    await screen.findByLabelText("Prompt");
    typeInto("Agent", "reviewer");
    typeInto("Prompt", "review the open pull requests");
    typeInto("Cron expression", "30 8 * * mon-fri");
    typeInto("Time zone", "Europe/Paris");
    client.GET.mockResolvedValue(listing([row()]));
    fireEvent.click(screen.getByRole("button", { name: "Add schedule" }));
    await waitFor(() => expect(client.POST).toHaveBeenCalledTimes(1));
    expect(client.POST.mock.calls[0]?.[1]).toEqual({
      body: {
        agent: "reviewer",
        prompt: "review the open pull requests",
        timetable: { kind: "cron", cron: "30 8 * * mon-fri", zone: "Europe/Paris" },
      },
    });
    expect(await screen.findByText("Schedule added.")).toBeTruthy();
    expect(await screen.findByRole("heading", { level: 3, name: "Coder" })).toBeTruthy();
  });

  it("creates a one-time schedule from a date and time as an instant", async () => {
    client.GET.mockResolvedValue(listing([]));
    client.POST.mockResolvedValueOnce(ok(row(), 201));
    render(<SchedulesPage />);
    await screen.findByLabelText("Prompt");
    typeInto("Prompt", "remind me");
    fireEvent.click(screen.getByRole("radio", { name: "Once" }));
    expect(screen.queryByLabelText("Cron expression")).toBeNull();
    typeInto("Date and time", "2999-01-01T09:30");
    fireEvent.click(screen.getByRole("button", { name: "Add schedule" }));
    await waitFor(() => expect(client.POST).toHaveBeenCalledTimes(1));
    const sent = client.POST.mock.calls[0]?.[1] as {
      body: { timetable: { kind: string; at: string } };
    };
    const body = sent.body;
    expect(body.timetable.kind).toBe("at");
    expect(body.timetable.at).toBe(new Date("2999-01-01T09:30").toISOString());
  });

  it("does not ask the server what it can see is wrong, and says it beside the field", async () => {
    client.GET.mockResolvedValue(listing([]));
    render(<SchedulesPage />);
    await screen.findByLabelText("Prompt");
    fireEvent.click(screen.getByRole("button", { name: "Add schedule" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("cannot be empty");
    expect(screen.getByLabelText("Prompt").getAttribute("aria-invalid")).toBe("true");
    expect(screen.getByLabelText("Prompt").getAttribute("aria-describedby")).toContain(alert.id);
    expect(document.activeElement).toBe(screen.getByLabelText("Prompt"));
    expect(client.POST).not.toHaveBeenCalled();
  });

  it.each([
    ["bad_cron", "timetable.cron", "Cron expression", /not a cron expression/],
    ["never_fires", "timetable.cron", "Cron expression", /never fires/],
    ["bad_zone", "timetable.zone", "Time zone", /time zone is not known/],
    ["unknown_agent", "agent", "Agent", /cannot send to that agent/],
    ["empty_prompt", "prompt", "Prompt", /prompt is empty/],
    ["prompt_too_long", "prompt", "Prompt", /longer than a message/],
  ])("shows the refusal %s next to the field %s", async (code, at, label, words) => {
    client.GET.mockResolvedValue(listing([]));
    client.POST.mockResolvedValueOnce(
      refused(422, { code, at, detail: "server words that must not be shown" }),
    );
    render(<SchedulesPage />);
    await screen.findByLabelText("Prompt");
    typeInto("Prompt", "go");
    typeInto("Cron expression", "0 9 * * *");
    fireEvent.click(screen.getByRole("button", { name: "Add schedule" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toMatch(words);
    const field = screen.getByLabelText(label);
    expect(field.getAttribute("aria-invalid")).toBe("true");
    expect(field.getAttribute("aria-describedby")).toContain(alert.id);
    expect(document.activeElement).toBe(field);
  });

  it("moves the focus in the same commit that shows the refusal, not a tick later", async () => {
    client.GET.mockResolvedValue(listing([]));
    client.POST.mockResolvedValueOnce(
      refused(422, { code: "unknown_agent", at: "agent", detail: "unused" }),
    );
    render(<SchedulesPage />);
    await screen.findByLabelText("Prompt");
    typeInto("Prompt", "go");
    typeInto("Cron expression", "0 9 * * *");
    // what the page's focus is the moment the alert enters the DOM (a mutation callback runs before any passive effect)
    const seen = new Promise<Element | null>((resolve) => {
      const watch = new MutationObserver(() => {
        if (!document.querySelector('[role="alert"]')) return;
        watch.disconnect();
        resolve(document.activeElement);
      });
      watch.observe(document.body, { childList: true, subtree: true });
    });
    fireEvent.click(screen.getByRole("button", { name: "Add schedule" }));
    expect(await seen).toBe(screen.getByLabelText("Agent"));
  });

  it("names the `at` field when the instant is refused as past", async () => {
    client.GET.mockResolvedValue(listing([]));
    client.POST.mockResolvedValueOnce(refused(422, { code: "at_in_past", at: "timetable.at" }));
    render(<SchedulesPage />);
    await screen.findByLabelText("Prompt");
    typeInto("Prompt", "go");
    fireEvent.click(screen.getByRole("radio", { name: "Once" }));
    typeInto("Date and time", "2999-01-01T09:30");
    fireEvent.click(screen.getByRole("button", { name: "Add schedule" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("not in the future");
    expect(screen.getByLabelText("Date and time").getAttribute("aria-invalid")).toBe("true");
  });

  it("says too_many_schedules as a whole, not beside a field, and reads the list again", async () => {
    client.GET.mockResolvedValue(listing([]));
    client.POST.mockResolvedValueOnce(refused(409, { code: "too_many_schedules" }));
    render(<SchedulesPage />);
    await screen.findByLabelText("Prompt");
    typeInto("Prompt", "go");
    typeInto("Cron expression", "0 9 * * *");
    const reads = client.GET.mock.calls.length;
    fireEvent.click(screen.getByRole("button", { name: "Add schedule" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("50 schedules");
    expect(document.querySelector('[data-slot="field-error"]')).toBeNull();
    await waitFor(() => expect(client.GET.mock.calls.length).toBeGreaterThan(reads));
  });

  it("offers no form at the limit", async () => {
    client.GET.mockResolvedValue(listing([row()], 50));
    render(<SchedulesPage />);
    await screen.findByRole("heading", { level: 3, name: "Coder" });
    expect(screen.getByText(/the most one person can have/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Add a schedule" })).toBeNull();
  });

  it("deletes only after a confirmation, and says the thread stays", async () => {
    client.GET.mockResolvedValue(listing([row({ threadId: "t-1" })]));
    client.DELETE.mockResolvedValueOnce({
      response: { status: 200, ok: true, headers: new Headers() },
    });
    render(<SchedulesPage />);
    await screen.findByRole("heading", { level: 3, name: "Coder" });
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    const dialog = await screen.findByRole("alertdialog");
    expect(dialog.textContent).toContain("The chat its firings made stays");
    expect(client.DELETE).not.toHaveBeenCalled();
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
    expect(client.DELETE).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    fireEvent.click(
      within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Delete" }),
    );
    await waitFor(() => expect(client.DELETE).toHaveBeenCalledTimes(1));
    expect(client.DELETE.mock.calls[0]).toEqual([
      "/api/schedules/{scheduleId}",
      { params: { path: { scheduleId: "s-abcdefghijkl" } } },
    ]);
    await waitFor(() =>
      expect(screen.queryByRole("heading", { level: 3, name: "Coder" })).toBeNull(),
    );
    expect(screen.getByText("You have no schedules yet.")).toBeTruthy();
  });

  it("keeps the dialog and says why when a delete fails", async () => {
    client.DELETE.mockResolvedValueOnce(refused(503, { detail: "the store is down" }));
    render(<SchedulesPage />);
    await screen.findByRole("heading", { level: 3, name: "Coder" });
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    fireEvent.click(
      within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Delete" }),
    );
    expect((await screen.findByRole("alert")).textContent).toContain("the store is down");
    expect(screen.getByRole("alertdialog")).toBeTruthy();
  });

  it("says in words what a deployment without schedules, a failed read and a sign-out are told", async () => {
    client.GET.mockResolvedValueOnce(refused(404, {}));
    const first = render(<SchedulesPage />);
    expect(await screen.findByText("This deployment does not offer schedules.")).toBeTruthy();
    first.unmount();
    client.GET.mockResolvedValueOnce(refused(503, { detail: "the log is down" }));
    const second = render(<SchedulesPage />);
    expect((await screen.findByRole("alert")).textContent).toContain("the log is down");
    second.unmount();
    client.GET.mockResolvedValueOnce(refused(401, {}));
    render(<SchedulesPage />);
    expect(await screen.findByText(/You are signed out/)).toBeTruthy();
  });
});
