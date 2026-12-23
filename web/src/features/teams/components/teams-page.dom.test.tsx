// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetUiConfig } from "@/features/chat/hooks/use-ui-config";
import type { ApiTeam, ApiTeamSummary } from "@/lib/api/types";

/*
 * `/teams` (ADR 0074): a person's saved team presets. The server enforces everything; the page lists them, says what a
 * deployment without presets or a person without access sees, and deletes one only after a confirmation, at the revision
 * it read.
 */
const client = vi.hoisted(() => ({
  GET: vi.fn(),
  POST: vi.fn(),
  PUT: vi.fn(),
  PATCH: vi.fn(),
  DELETE: vi.fn(),
}));
vi.mock("@/lib/api/client", async () => ({
  ...(await vi.importActual<typeof import("@/lib/api/client")>("@/lib/api/client")),
  api: (await import("../../../../mock/rpc-legacy-api")).legacyApi(client),
}));
vi.mock("@/features/session/components/account-menu", () => ({ TEAMS_LABEL: "My teams" }));

import { TeamsPage } from "./teams-page";

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

const ok = (data: unknown, status = 200) => ({
  data,
  response: { status, ok: true, headers: new Headers() },
});
const refused = (status: number, error: object = {}) => ({
  error: { status, ...error },
  response: { status, ok: false, headers: new Headers() },
});
const row = (over: Partial<ApiTeamSummary> = {}): ApiTeamSummary => ({
  id: "t-abcdefghijkl",
  name: "review-crew",
  title: "Review crew",
  lead: "lead",
  memberCount: 3,
  revision: "7",
  updatedAt: "2026-12-05T10:00:00Z",
  ...over,
});
const listing = (items: ApiTeamSummary[], held = items.length) => ok({ limit: 50, held, items });

beforeEach(() => {
  resetUiConfig();
  client.GET.mockReset().mockResolvedValue(listing([row()]));
  client.POST.mockReset();
  client.PUT.mockReset();
  client.DELETE.mockReset();
});
afterEach(cleanup);

describe("TeamsPage", () => {
  it("lists the person's teams with their members, lead and the count held", async () => {
    render(<TeamsPage />);
    const item = await screen.findByRole("listitem");
    expect(within(item).getByRole("heading", { name: "Review crew" })).toBeTruthy();
    expect(item.querySelector("[data-slot=name]")?.textContent).toBe("review-crew");
    expect(item.querySelector("[data-slot=members]")?.textContent).toBe("3 members");
    expect(item.querySelector("[data-slot=lead]")?.textContent).toBe("lead");
    expect(screen.getByText("(1 of 50)")).toBeTruthy();
    expect(client.GET.mock.calls[0]).toEqual(["/api/teams"]);
  });

  it("says so when the person has no teams", async () => {
    client.GET.mockResolvedValue(listing([]));
    render(<TeamsPage />);
    expect(await screen.findByText("You have no saved teams yet.")).toBeTruthy();
  });

  it("says what a 404, a 403 and a 401 mean, in words", async () => {
    client.GET.mockResolvedValue(refused(404));
    const first = render(<TeamsPage />);
    expect(await screen.findByText("This deployment does not offer teams.")).toBeTruthy();
    first.unmount();
    client.GET.mockResolvedValue(refused(403));
    const second = render(<TeamsPage />);
    expect(await screen.findByText(/Your roles grant no access/)).toBeTruthy();
    second.unmount();
    client.GET.mockResolvedValue(refused(401));
    render(<TeamsPage />);
    expect(await screen.findByText(/You are signed out/)).toBeTruthy();
  });

  it("shows a failed read with a way to try again", async () => {
    client.GET.mockResolvedValueOnce(refused(503, { detail: "the store is down" }));
    render(<TeamsPage />);
    expect((await screen.findByRole("alert")).textContent).toContain("the store is down");
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("listitem")).toBeTruthy();
  });

  it("deletes only after a confirmation, at the revision it read, and drops the row", async () => {
    client.DELETE.mockResolvedValue({
      response: { status: 204, ok: true, headers: new Headers() },
    });
    render(<TeamsPage />);
    fireEvent.click(await screen.findByRole("button", { name: /Delete/ }));
    expect(client.DELETE).not.toHaveBeenCalled();
    fireEvent.click(await screen.findByRole("button", { name: "Cancel" }));
    expect(client.DELETE).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: /Delete/ }));
    const dialog = await screen.findByRole("alertdialog");
    fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(screen.queryByRole("listitem")).toBeNull());
    expect(client.DELETE).toHaveBeenCalledWith("/api/teams/{teamId}", {
      params: { path: { teamId: "t-abcdefghijkl" }, query: { revision: "7" } },
    });
    expect(screen.getByText("You have no saved teams yet.")).toBeTruthy();
  });

  it("treats a delete of a team that is already gone as a delete", async () => {
    client.DELETE.mockResolvedValue(refused(404));
    render(<TeamsPage />);
    fireEvent.click(await screen.findByRole("button", { name: /Delete/ }));
    const dialog = await screen.findByRole("alertdialog");
    fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(screen.queryByRole("listitem")).toBeNull());
  });

  it("on a stale revision keeps the dialog, says why and reads the list again", async () => {
    client.DELETE.mockResolvedValue(refused(409, { code: "stale_revision" }));
    render(<TeamsPage />);
    fireEvent.click(await screen.findByRole("button", { name: /Delete/ }));
    const dialog = await screen.findByRole("alertdialog");
    fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    expect((await within(dialog).findByRole("alert")).textContent).toMatch(/changed since/);
    // the page also reads the configuration once; the list is read twice
    await waitFor(() =>
      expect(client.GET.mock.calls.filter(([path]) => path === "/api/teams")).toHaveLength(2),
    );
  });
});

describe("TeamsPage editor", () => {
  const TEAMS = {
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
  const full: ApiTeam = {
    id: "t-abcdefghijkl",
    revision: "7",
    updatedAt: "2026-12-05T10:00:00Z",
    name: "review-crew",
    title: "Review crew",
    lead: "boss",
    members: [
      { name: "boss", target: { agentId: "chat" }, role: "" },
      { name: "coder", target: { agentId: "coder" }, role: "" },
    ],
    charter: "",
    maxHandoffs: 6,
    handoffApproval: "ask",
    pushTokens: 24000,
  };
  const serve = (config: object | null, team: ApiTeam = full) => {
    client.GET.mockImplementation(async (path: string) => {
      if (path === "/api/config") return ok(config ? { teams: config } : {});
      if (path === "/api/agents")
        return ok([
          { id: "chat", name: "Chat" },
          { id: "coder", name: "Coder" },
        ]);
      if (path === "/api/registry") return ok({ sources: [] });
      if (path === "/api/teams/{teamId}") return ok(team);
      return listing([row()]);
    });
  };

  it("offers no editor when the configuration has no `teams`", async () => {
    serve(null);
    render(<TeamsPage />);
    await screen.findByRole("listitem");
    expect(screen.queryByRole("button", { name: "New team" })).toBeNull();
    expect(screen.queryByRole("button", { name: /^Edit/ })).toBeNull();
  });

  it("makes a team: posts the form, then lists the new row with a notice", async () => {
    serve(TEAMS);
    client.POST.mockImplementation(async (_: string, options: { body: { title: string } }) =>
      ok({ ...full, id: "t-zzzzzzzzzzzz", title: options.body.title, name: "new" }, 201),
    );
    render(<TeamsPage />);
    fireEvent.click(await screen.findByRole("button", { name: "New team" }));
    expect(await screen.findByRole("heading", { name: "New team" })).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Title"), { target: { value: "New" } });
    await waitFor(() => expect(screen.getAllByLabelText("Agent")[0]).toBeTruthy());
    const [first, second] = screen.getAllByLabelText("Agent");
    if (!first || !second) throw new Error("no members");
    fireEvent.change(first, { target: { value: "chat" } });
    fireEvent.change(second, { target: { value: "coder" } });
    fireEvent.click(screen.getByRole("button", { name: "Save team" }));
    expect(await screen.findByText("Saved “New”.")).toBeTruthy();
    expect(client.POST).toHaveBeenCalledWith(
      "/api/teams",
      expect.objectContaining({
        body: expect.objectContaining({ name: "new", title: "New", lead: "chat" }),
      }),
    );
    expect(screen.getAllByRole("listitem")).toHaveLength(2);
    expect(screen.getByText("(2 of 50)")).toBeTruthy();
  });

  it("keeps the form and says a refusal beside its field", async () => {
    serve(TEAMS);
    client.POST.mockResolvedValue(
      refused(422, { code: "member_agent_refused", at: "members.1.agentId" }),
    );
    render(<TeamsPage />);
    fireEvent.click(await screen.findByRole("button", { name: "New team" }));
    fireEvent.change(await screen.findByLabelText("Title"), { target: { value: "New" } });
    fireEvent.click(screen.getByRole("button", { name: "Save team" }));
    const words = await screen.findByText(/Member 2: you may not use this agent/);
    const second = screen.getAllByLabelText("Agent")[1] as HTMLElement;
    expect(second.getAttribute("aria-describedby")).toBe(words.id);
    expect((screen.getByLabelText("Title") as HTMLInputElement).value).toBe("New");
  });

  it("edits a team: opens it whole, replaces it at the revision it read, and updates the row", async () => {
    serve(TEAMS);
    client.PUT.mockImplementation(async (_: string, options: { body: { title: string } }) =>
      ok({ ...full, title: options.body.title, revision: "8" }),
    );
    render(<TeamsPage />);
    fireEvent.click(await screen.findByRole("button", { name: "Edit Review crew" }));
    const title = (await screen.findByLabelText("Title")) as HTMLInputElement;
    expect(title.value).toBe("Review crew");
    fireEvent.change(title, { target: { value: "Better crew" } });
    fireEvent.click(screen.getByRole("button", { name: "Save changes" }));
    expect(await screen.findByText("Saved “Better crew”.")).toBeTruthy();
    expect(client.PUT).toHaveBeenCalledWith("/api/teams/{teamId}", {
      params: { path: { teamId: "t-abcdefghijkl" } },
      body: expect.objectContaining({ title: "Better crew", revision: "7", lead: "boss" }),
    });
    const item = screen.getByRole("listitem");
    expect(within(item).getByRole("heading", { name: "Better crew" })).toBeTruthy();
  });

  it("on a stale revision keeps what was typed and loads the current version on request", async () => {
    serve(TEAMS);
    client.PUT.mockResolvedValue(refused(409, { code: "stale_revision" }));
    render(<TeamsPage />);
    fireEvent.click(await screen.findByRole("button", { name: "Edit Review crew" }));
    fireEvent.change(await screen.findByLabelText("Title"), { target: { value: "Mine" } });
    fireEvent.click(screen.getByRole("button", { name: "Save changes" }));
    expect((await screen.findByRole("alert")).textContent).toMatch(/changed elsewhere/);
    expect((screen.getByLabelText("Title") as HTMLInputElement).value).toBe("Mine");
    serve(TEAMS, { ...full, title: "Theirs", revision: "9" });
    fireEvent.click(screen.getByRole("button", { name: "Load the current version" }));
    await waitFor(() =>
      expect((screen.getByLabelText("Title") as HTMLInputElement).value).toBe("Theirs"),
    );
    expect(client.PUT).toHaveBeenCalledTimes(1);
  });

  it("keeps the list when Cancel is pressed while the current version is still being read", async () => {
    serve(TEAMS);
    client.PUT.mockResolvedValue(refused(409, { code: "stale_revision" }));
    render(<TeamsPage />);
    fireEvent.click(await screen.findByRole("button", { name: "Edit Review crew" }));
    fireEvent.click(await screen.findByRole("button", { name: "Save changes" }));
    const load = await screen.findByRole("button", { name: "Load the current version" });
    let answer: (value: unknown) => void = () => {};
    client.GET.mockImplementation(
      () =>
        new Promise((resolve) => {
          answer = resolve;
        }),
    );
    fireEvent.click(load);
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await act(async () => answer(ok({ ...full, title: "Theirs", revision: "9" })));
    expect(screen.getByRole("list", { name: "Your teams" })).toBeTruthy();
    expect(screen.queryByLabelText("Title")).toBeNull();
  });

  it("says a team that is gone when it is opened, and reads the list again", async () => {
    serve(TEAMS);
    render(<TeamsPage />);
    const edit = await screen.findByRole("button", { name: "Edit Review crew" });
    client.GET.mockImplementation(async (path: string) =>
      path === "/api/teams/{teamId}" ? refused(404) : listing([]),
    );
    fireEvent.click(edit);
    expect(await screen.findByText("This team no longer exists.")).toBeTruthy();
    await waitFor(() => expect(screen.getByText("You have no saved teams yet.")).toBeTruthy());
  });

  it("closes the form on Cancel without writing", async () => {
    serve(TEAMS);
    render(<TeamsPage />);
    fireEvent.click(await screen.findByRole("button", { name: "New team" }));
    fireEvent.click(await screen.findByRole("button", { name: "Cancel" }));
    expect(await screen.findByRole("list", { name: "Your teams" })).toBeTruthy();
    expect(client.POST).not.toHaveBeenCalled();
  });
});
