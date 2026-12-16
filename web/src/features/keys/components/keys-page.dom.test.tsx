// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ApiKeyView } from "@/lib/api/types";

/*
 * `/keys` (Q184): a person's API keys, each with its scopes, its mode in words and its end, the limit of a followed maker's
 * roles named when the orchestrator serves it, and a revoke that is sent only after a confirmation.
 */
const client = vi.hoisted(() => ({ GET: vi.fn(), POST: vi.fn(), PATCH: vi.fn(), DELETE: vi.fn() }));
vi.mock("@/lib/api/client", async () => ({
  ...(await vi.importActual<typeof import("@/lib/api/client")>("@/lib/api/client")),
  api: (await import("../../../../mock/rpc-legacy-api")).legacyApi(client),
}));

import { KeysPage } from "./keys-page";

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
const key = (over: Partial<ApiKeyView> = {}): ApiKeyView => ({
  id: "k-aaaaaaaaaaaa",
  name: "Pipeline",
  scopes: ["thread.write", "agent.invoke"],
  last4: "wxyz",
  rolesMode: "snapshot",
  createdAt: "2026-12-01T10:00:00Z",
  expiresAt: "2999-01-05T10:00:00Z",
  ...over,
});
const listing = (keys: ApiKeyView[], followRolesMaxAgeHours?: number) =>
  ok({ keys, ...(followRolesMaxAgeHours === undefined ? {} : { followRolesMaxAgeHours }) });

beforeEach(() => {
  client.GET.mockReset().mockResolvedValue(listing([key()], 168));
  client.DELETE.mockReset();
});
afterEach(cleanup);

describe("KeysPage", () => {
  it("lists each key with its name, last four, scopes, mode and end, and never a key", async () => {
    client.GET.mockResolvedValue(
      listing([key(), key({ id: "k-bbbbbbbbbbbb", name: "Cron", rolesMode: "follow" })], 168),
    );
    render(<KeysPage />);
    expect(screen.getByRole("heading", { level: 1, name: "My API keys" })).toBeTruthy();
    await screen.findByText("Pipeline");
    expect(screen.getByRole("heading", { level: 2, name: /Your keys/ }).textContent).toContain(
      "(2)",
    );
    const rows = Array.from(document.querySelectorAll("li[data-key]")) as HTMLElement[];
    expect(rows).toHaveLength(2);
    const first = rows[0] as HTMLElement;
    expect(first.textContent).toContain("…wxyz");
    expect(first.querySelector('[data-slot="key-scopes"]')?.textContent).toContain(
      "thread.write, agent.invoke",
    );
    expect(first.querySelector('[data-slot="key-mode"]')?.textContent).toContain(
      "Keeps your roles from when it was made",
    );
    expect(first.querySelector('[data-slot="key-ends"]')?.textContent).toBe("Ends 2999-01-05.");
    expect(first.querySelector('[data-slot="key-follow-limit"]')).toBeNull();
  });

  it("names the stale limit on a key that follows, and none on one that does not", async () => {
    client.GET.mockResolvedValue(listing([key({ rolesMode: "follow" })], 168));
    render(<KeysPage />);
    const note = await screen.findByText(/has not seen you signed in for 7 days/);
    expect(note.getAttribute("data-slot")).toBe("key-follow-limit");
  });

  it("does not make up a limit the orchestrator did not serve", async () => {
    client.GET.mockResolvedValue(listing([key({ rolesMode: "follow" })]));
    render(<KeysPage />);
    const note = await screen.findByText(/has not seen you signed in for a while/);
    expect(note.textContent).not.toMatch(/\d/);
  });

  it("says a key that has ended has ended", async () => {
    client.GET.mockResolvedValue(listing([key({ expiresAt: "2020-01-05T10:00:00Z" })], 168));
    render(<KeysPage />);
    await screen.findByText("Pipeline");
    expect(document.querySelector('[data-slot="key-ends"]')?.textContent).toBe("Ended 2020-01-05.");
  });

  it("says there are none", async () => {
    client.GET.mockResolvedValue(listing([]));
    render(<KeysPage />);
    expect(await screen.findByText("You have no API keys.")).toBeTruthy();
  });

  it("revokes only after a confirmation, says what happens, and drops the key from the list", async () => {
    client.DELETE.mockResolvedValueOnce({
      response: { status: 204, ok: true, headers: new Headers() },
    });
    render(<KeysPage />);
    await screen.findByText("Pipeline");
    fireEvent.click(screen.getByRole("button", { name: "Revoke Pipeline" }));
    const dialog = await screen.findByRole("alertdialog");
    expect(dialog.textContent).toContain("stops working at once");
    expect(dialog.textContent).toContain("schedules made with it stop");
    expect(client.DELETE).not.toHaveBeenCalled();
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
    expect(client.DELETE).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Revoke Pipeline" }));
    fireEvent.click(
      within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Revoke" }),
    );
    await waitFor(() => expect(client.DELETE).toHaveBeenCalledTimes(1));
    expect(client.DELETE.mock.calls[0]).toEqual([
      "/api/me/api-keys/{keyId}",
      { params: { path: { keyId: "k-aaaaaaaaaaaa" } } },
    ]);
    expect(await screen.findByText("You have no API keys.")).toBeTruthy();
    expect(screen.getByText(/Revoked “Pipeline”/)).toBeTruthy();
  });

  it("keeps the dialog and says why when a revoke fails", async () => {
    client.DELETE.mockResolvedValueOnce(refused(503, { detail: "the store is down" }));
    render(<KeysPage />);
    await screen.findByText("Pipeline");
    fireEvent.click(screen.getByRole("button", { name: "Revoke Pipeline" }));
    fireEvent.click(
      within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Revoke" }),
    );
    await waitFor(() =>
      expect(within(screen.getByRole("alertdialog")).getByRole("alert").textContent).toContain(
        "the store is down",
      ),
    );
    expect(screen.getByText("Pipeline")).toBeTruthy();
  });

  it("says a deployment without keys has none, and a signed-out person to sign in", async () => {
    client.GET.mockResolvedValue(refused(404, { code: "api_keys_disabled" }));
    render(<KeysPage />);
    expect(await screen.findByText("This deployment does not offer API keys.")).toBeTruthy();
    cleanup();
    client.GET.mockResolvedValue(refused(401, {}));
    render(<KeysPage />);
    expect(await screen.findByText(/You are signed out/)).toBeTruthy();
  });
});
