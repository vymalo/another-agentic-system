// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

/*
 * `/links` (ADR 0064): the GitHub link with its login, an Unlink behind a confirmation, a Link that starts the browser flow
 * only for a person who holds `account.link`, and the page's second job: finishing a flow GitHub sent the browser back from.
 */
const client = vi.hoisted(() => ({ GET: vi.fn(), POST: vi.fn(), PATCH: vi.fn(), DELETE: vi.fn() }));
vi.mock("@/lib/api/client", async () => ({
  ...(await vi.importActual<typeof import("@/lib/api/client")>("@/lib/api/client")),
  api: (await import("../../../../mock/rpc-legacy-api")).legacyApi(client),
}));
const me = vi.hoisted(() => ({ value: { status: "ready", me: null } as unknown }));
vi.mock("@/features/me/hooks/use-me", () => ({ useMe: () => me.value }));

import { LinksPage } from "./links-page";

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

const ok = (data: unknown) => ({
  data,
  response: { status: 200, ok: true, headers: new Headers() },
});
const refused = (status: number, error: object) => ({
  error: { status, ...error },
  response: { status, ok: false, headers: new Headers() },
});
const person = (permissions: string[]) => ({
  status: "ready",
  me: {
    user: "u",
    roles: [],
    agents: { read: [], invoke: [] },
    permissions: permissions.map((permission) => ({ permission })),
  },
});
const linked = {
  available: true,
  state: "linked",
  id: 1,
  login: "octocat",
  linkedAt: "2026-12-03T12:00:00Z",
};
const unlinked = { available: true, state: "unlinked" };
const GET = "/api/me/links";
const START = "/api/me/links/github";

const listing = (github: object) => ok({ github });

beforeEach(() => {
  me.value = person(["account.link"]);
  client.GET.mockReset().mockResolvedValue(listing(unlinked));
  client.POST.mockReset();
  client.DELETE.mockReset();
  window.history.replaceState(null, "", "/links");
});
afterEach(cleanup);

describe("LinksPage", () => {
  it("shows the linked login and the day, and an Unlink", async () => {
    client.GET.mockResolvedValue(listing(linked));
    render(<LinksPage />);
    expect(screen.getByRole("heading", { level: 1, name: "Linked accounts" })).toBeTruthy();
    await screen.findByText("octocat");
    expect(screen.getByText("Since 2026-12-03.")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Unlink GitHub" })).toBeTruthy();
    expect(client.GET).toHaveBeenCalledWith(GET);
  });

  it("says in a short note when the deployment links no accounts, and offers no Link", async () => {
    client.GET.mockResolvedValue(listing({ available: false, state: "unlinked" }));
    render(<LinksPage />);
    await screen.findByText("This deployment does not link accounts.");
    expect(screen.queryByRole("button", { name: "Link GitHub" })).toBeNull();
  });

  it("unlinks only after the confirmation", async () => {
    client.GET.mockResolvedValue(listing(linked));
    client.DELETE.mockResolvedValue(ok({ revokedAtGitHub: true }));
    render(<LinksPage />);
    fireEvent.click(await screen.findByRole("button", { name: "Unlink GitHub" }));
    const dialog = await screen.findByRole("alertdialog");
    expect(client.DELETE).not.toHaveBeenCalled();
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
    expect(client.DELETE).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Unlink GitHub" }));
    fireEvent.click(
      within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Unlink" }),
    );
    await screen.findByText("GitHub is unlinked.");
    expect(client.DELETE).toHaveBeenCalledWith(START);
    expect(screen.getByText("Not linked.")).toBeTruthy();
  });

  it("offers to remove the link here when GitHub cannot be reached, with force", async () => {
    client.GET.mockResolvedValue(listing(linked));
    client.DELETE.mockResolvedValueOnce(
      refused(503, { detail: "the provider could not be reached", code: "provider_unavailable" }),
    ).mockResolvedValueOnce(ok({ revokedAtGitHub: false }));
    render(<LinksPage />);
    fireEvent.click(await screen.findByRole("button", { name: "Unlink GitHub" }));
    fireEvent.click(
      within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Unlink" }),
    );
    const again = await screen.findByRole("button", { name: "Remove here anyway" });
    expect(screen.getByRole("alert").textContent).toContain("stays at github.com");
    fireEvent.click(again);
    await screen.findByText(/still at github.com/);
    expect(client.DELETE).toHaveBeenLastCalledWith(START, { params: { query: { force: true } } });
  });

  it("starts the flow with this page as the redirect address and sends the browser to the URL given", async () => {
    client.POST.mockResolvedValue(
      ok({ authorizeUrl: "https://github.example.test/consent", expiresAt: "x" }),
    );
    const assign = vi.fn();
    vi.stubGlobal("location", {
      ...window.location,
      origin: "https://chat.example.test",
      search: "",
      pathname: "/links",
      assign,
    });
    render(<LinksPage />);
    fireEvent.click(await screen.findByRole("button", { name: "Link GitHub" }));
    await waitFor(() => expect(assign).toHaveBeenCalledWith("https://github.example.test/consent"));
    expect(client.POST).toHaveBeenCalledWith(START, {
      body: { redirectUri: "https://chat.example.test/links" },
    });
    vi.unstubAllGlobals();
  });

  it("shows no Link to a person without account.link, and says why", async () => {
    me.value = person(["thread.read"]);
    render(<LinksPage />);
    await screen.findByText("Not linked.");
    expect(screen.queryByRole("button", { name: "Link GitHub" })).toBeNull();
    expect(screen.getByText(/do not let you link an account/)).toBeTruthy();
  });

  it("shows the server's words when the start is refused", async () => {
    client.POST.mockResolvedValue(refused(429, { detail: "slow down", code: "rate_limited" }));
    render(<LinksPage />);
    fireEvent.click(await screen.findByRole("button", { name: "Link GitHub" }));
    await screen.findByText("Too many attempts. Try again in a minute.");
  });

  it("finishes a flow GitHub sent the browser back from, strips the query and keeps nothing", async () => {
    window.history.replaceState(null, "", "/links?code=abc&state=xyz");
    client.POST.mockResolvedValue(ok(linked));
    render(<LinksPage />);
    await screen.findByText("GitHub is linked.");
    expect(client.POST).toHaveBeenCalledWith("/api/me/links/github/complete", {
      body: { code: "abc", state: "xyz" },
    });
    expect(window.location.search).toBe("");
  });

  it("says what the flow's refusal means", async () => {
    window.history.replaceState(null, "", "/links?code=abc&state=xyz");
    client.POST.mockResolvedValue(refused(409, { detail: "taken", code: "account_taken" }));
    render(<LinksPage />);
    await screen.findByText("That GitHub account is linked to another person here.");
  });

  it("says so when the person refused at GitHub, and sends nothing", async () => {
    window.history.replaceState(null, "", "/links?error=access_denied&state=xyz");
    render(<LinksPage />);
    await screen.findByText("You did not allow GitHub to link the account.");
    expect(client.POST).not.toHaveBeenCalled();
  });
});
