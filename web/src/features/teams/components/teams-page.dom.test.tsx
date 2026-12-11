// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ApiTeamSummary } from "@/lib/api/types";

/*
 * `/teams` (ADR 0074): a person's saved team presets. The server enforces everything; the page lists them, says what a
 * deployment without presets or a person without access sees, and deletes one only after a confirmation, at the revision
 * it read.
 */
const client = vi.hoisted(() => ({ GET: vi.fn(), POST: vi.fn(), PATCH: vi.fn(), DELETE: vi.fn() }));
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
  client.GET.mockReset().mockResolvedValue(listing([row()]));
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
    await waitFor(() => expect(client.GET.mock.calls.length).toBe(2));
  });
});
