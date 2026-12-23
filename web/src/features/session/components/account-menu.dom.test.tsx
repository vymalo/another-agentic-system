// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import type { MeState } from "@/features/me/hooks/use-me";
import type { ApiMe } from "@/lib/api/types";
import { setBrowserAuth } from "@/lib/auth/config";
import { navigation } from "@/lib/auth/navigation";
import { SIGN_OUT_FAILED, setSignOutFailed } from "@/lib/auth/sign-out-failed";

/*
 * The account menu at the foot of the sidebar, and the no-access screen's button: who the person is and
 * **Sign out**, which in browser mode revokes and deletes (`lib/auth/sign-out.ts`) and with an edge goes
 * to oauth2-proxy's sign-out, back to the start page.
 */
const state = vi.hoisted(() => ({
  me: { status: "loading", me: null } as MeState,
  signOut: vi.fn(async () => {}),
  /** `prompts` of the configuration: its presence is the capability. */
  prompts: undefined as undefined | { limit: number },
  /** `ui.languages` of the configuration: the four, unless a test says otherwise. */
  languages: ["en-GB", "fr-FR", "gsw-CH", "fur-IT"] as readonly string[],
}));
vi.mock("@/features/me/hooks/use-me", () => ({ useMe: () => state.me }));
vi.mock("@/features/chat/hooks/use-ui-config", () => ({
  usePromptsConfig: () => state.prompts,
  useLanguages: () => state.languages,
}));
vi.mock("@/lib/auth/sign-out", () => ({ signOut: state.signOut, isSigningOut: () => false }));

import { LANGUAGE_KEY, PAGE_LANGUAGE, resetLanguage } from "@/lib/language";
import { AccountMenu, SIGN_OUT_LABEL, SignOutButton } from "./account-menu";

// Radix measures its popper content; jsdom has no layout
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

const ME: ApiMe = {
  user: "ada@example.com",
  email: "Ada@Example.com",
  name: "Ada Lovelace",
  roles: ["user"],
  permissions: [],
  agents: { read: ["*"], invoke: ["*"] },
};

let go: ReturnType<typeof vi.spyOn>;
beforeEach(() => {
  state.me = { status: "ready", me: ME };
  state.signOut.mockClear();
  state.prompts = undefined;
  state.languages = ["en-GB", "fr-FR", "gsw-CH", "fur-IT"];
  localStorage.clear();
  resetLanguage();
  document.documentElement.lang = PAGE_LANGUAGE;
  go = vi.spyOn(navigation, "go").mockImplementation(() => {});
});
afterEach(() => {
  cleanup();
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
  setBrowserAuth(undefined);
});

async function openMenu() {
  const trigger = await screen.findByRole("button", { name: "Account: Ada@Example.com" });
  fireEvent.keyDown(trigger, { key: "Enter" });
  return screen.findByRole("menu");
}

describe("the account menu", () => {
  it("says so under the account when this browser's sign-in data could not be cleared, and offers sign out again", async () => {
    setBrowserAuth({ issuer: "https://id.example", clientId: "web", scope: "openid" });
    render(<AccountMenu />, { wrapper: TooltipProvider });
    await openMenu();
    fireEvent.click(screen.getByRole("menuitem", { name: SIGN_OUT_LABEL }));
    act(() => setSignOutFailed(true));
    expect(screen.getByRole("alert").textContent).toBe(SIGN_OUT_FAILED);
    await openMenu();
    const item = screen.getByRole("menuitem", { name: SIGN_OUT_LABEL });
    expect(item.getAttribute("aria-disabled")).not.toBe("true");
    act(() => setSignOutFailed(false));
  });

  it("names the person and, with an edge, signs out at oauth2-proxy and comes back to the start page", async () => {
    vi.stubEnv("NEXT_PUBLIC_SIGN_IN_PATH", "/oauth2/start");
    setBrowserAuth(null);
    render(<AccountMenu />, { wrapper: TooltipProvider });
    const menu = await openMenu();
    expect(menu.textContent).toContain("Signed in as Ada@Example.com");
    fireEvent.click(screen.getByRole("menuitem", { name: SIGN_OUT_LABEL }));
    expect(go).toHaveBeenCalledWith("/oauth2/sign_out?rd=%2F");
    expect(state.signOut).not.toHaveBeenCalled();
  });

  it("signs out of the browser's own session in browser mode, and never through the edge", async () => {
    vi.stubEnv("NEXT_PUBLIC_SIGN_IN_PATH", "/oauth2/start");
    setBrowserAuth({ issuer: "https://id.example", clientId: "web", scope: "openid" });
    render(<AccountMenu />, { wrapper: TooltipProvider });
    await openMenu();
    fireEvent.click(screen.getByRole("menuitem", { name: SIGN_OUT_LABEL }));
    await waitFor(() => expect(state.signOut).toHaveBeenCalledTimes(1));
    expect(go).not.toHaveBeenCalled();
  });

  it("has no Sign out where there is no sign-in to end, and nothing at all without a person", async () => {
    setBrowserAuth(null);
    const { container, rerender } = render(<AccountMenu />, { wrapper: TooltipProvider });
    const menu = await openMenu();
    expect(menu.textContent).toContain("Signed in as Ada@Example.com");
    expect(screen.queryByRole("menuitem", { name: SIGN_OUT_LABEL })).toBeNull();
    fireEvent.keyDown(menu, { key: "Escape" });
    state.me = { status: "unknown", me: null };
    rerender(<AccountMenu />);
    expect(container.querySelector('[data-slot="account"]')).toBeNull();
  });

  it("links to the usage page, whatever the person's roles are and with or without a sign-in to end", async () => {
    setBrowserAuth(null);
    state.me = { status: "ready", me: { ...ME, roles: [], permissions: [] } };
    render(<AccountMenu />, { wrapper: TooltipProvider });
    await openMenu();
    const usage = screen.getByRole("menuitem", { name: "Usage" });
    expect(usage.getAttribute("href")).toBe("/usage");
  });

  it("links to My prompts when the deployment has a prompt library, whatever the person's roles are, and not otherwise", async () => {
    setBrowserAuth(null);
    state.me = { status: "ready", me: { ...ME, roles: [], permissions: [] } };
    const { unmount } = render(<AccountMenu />, { wrapper: TooltipProvider });
    await openMenu();
    expect(screen.queryByRole("menuitem", { name: "My prompts" })).toBeNull();
    unmount();
    state.prompts = { limit: 100 };
    render(<AccountMenu />, { wrapper: TooltipProvider });
    await openMenu();
    expect(screen.getByRole("menuitem", { name: "My prompts" }).getAttribute("href")).toBe(
      "/prompts",
    );
  });

  it("links to My tool servers only for a person whose roles hold tools.user.add, as GET /api/me says", async () => {
    setBrowserAuth(null);
    const { unmount } = render(<AccountMenu />, { wrapper: TooltipProvider });
    await openMenu();
    expect(screen.queryByRole("menuitem", { name: "My tool servers" })).toBeNull();
    unmount();
    state.me = {
      status: "ready",
      me: { ...ME, permissions: [{ permission: "tools.user.add" }] },
    };
    render(<AccountMenu />, { wrapper: TooltipProvider });
    await openMenu();
    expect(screen.getByRole("menuitem", { name: "My tool servers" }).getAttribute("href")).toBe(
      "/tools",
    );
  });

  it("waits for the deployment's kind before it offers Sign out", () => {
    vi.stubEnv("NEXT_PUBLIC_SIGN_IN_PATH", "/oauth2/start");
    state.me = { status: "unknown", me: null };
    setBrowserAuth(undefined);
    vi.stubGlobal(
      "fetch",
      vi.fn(() => new Promise<Response>(() => {})),
    );
    const { container } = render(<AccountMenu />, { wrapper: TooltipProvider });
    expect(container.querySelector('[data-slot="account"]')).toBeNull();
    vi.unstubAllGlobals();
  });
});

describe("the account menu's Language group", () => {
  const names = (group: HTMLElement) =>
    [...group.querySelectorAll('[role="menuitemradio"]')].map((item) => item.textContent);

  it("offers the deployment's languages by their own names, and choosing one puts it on the page at once", async () => {
    setBrowserAuth(null);
    render(<AccountMenu />, { wrapper: TooltipProvider });
    await openMenu();
    const group = screen.getByRole("group", { name: "Language" });
    expect(names(group)).toEqual([
      "English (United Kingdom)",
      "Français (France)",
      "Schweizerdeutsch (Schweiz)",
      "Furlan (Italie)",
    ]);
    // nothing chosen yet: the page is drawn in the export's own tag (`en`), which is not one of the four
    for (const item of group.querySelectorAll('[role="menuitemradio"]'))
      expect(item.getAttribute("aria-checked")).toBe("false");

    fireEvent.click(screen.getByRole("menuitemradio", { name: "Français (France)" }));
    await waitFor(() => expect(document.documentElement.lang).toBe("fr-FR"));
    expect(localStorage.getItem(LANGUAGE_KEY)).toBe("fr-FR");
    expect(
      screen.getByRole("menuitemradio", { name: "Français (France)" }).getAttribute("aria-checked"),
    ).toBe("true");
    // the menu stays open: the person may go on with it
    expect(screen.getByRole("group", { name: "Language" })).toBeTruthy();
  });

  it("draws a tag it has no name for as the tag itself, so a deployment's own list works", async () => {
    setBrowserAuth(null);
    state.languages = ["en-GB", "de-DE"];
    render(<AccountMenu />, { wrapper: TooltipProvider });
    await openMenu();
    expect(names(screen.getByRole("group", { name: "Language" }))).toEqual([
      "English (United Kingdom)",
      "de-DE",
    ]);
  });

  it("is not in the footer that has no account: the interface language is a person's setting", async () => {
    setBrowserAuth(null);
    state.me = { status: "unknown", me: null };
    const { container } = render(<AccountMenu />, { wrapper: TooltipProvider });
    expect(container.querySelector('[data-slot="theme"]')).not.toBeNull();
    expect(container.querySelector('[data-slot="account"]')).toBeNull();
    fireEvent.keyDown(screen.getByRole("button", { name: "Theme" }), { key: "Enter" });
    await screen.findByRole("group", { name: "Theme" });
    expect(screen.queryByRole("group", { name: "Language" })).toBeNull();
  });
});

describe("the no-access screen's Sign out", () => {
  it("is a button with an edge or in browser mode, and nothing otherwise", async () => {
    setBrowserAuth(null);
    const { rerender } = render(<SignOutButton />);
    expect(screen.queryByRole("button", { name: SIGN_OUT_LABEL })).toBeNull();
    vi.stubEnv("NEXT_PUBLIC_SIGN_IN_PATH", "/oauth2/start");
    rerender(<SignOutButton key="edge" />);
    fireEvent.click(await screen.findByRole("button", { name: SIGN_OUT_LABEL }));
    expect(go).toHaveBeenCalledWith("/oauth2/sign_out?rd=%2F");
    expect(screen.getByRole("button", { name: SIGN_OUT_LABEL })).toHaveProperty("disabled", true);
  });

  it("offers Delete my account only to a person whose roles hold account.delete, and opens the dialog with the key", async () => {
    render(<AccountMenu />, { wrapper: TooltipProvider });
    const menu = await openMenu();
    expect(menu.textContent).not.toContain("Delete my account");
    cleanup();
    state.me = {
      status: "ready",
      me: { ...ME, permissions: [{ permission: "account.delete" }] },
    };
    render(<AccountMenu />, { wrapper: TooltipProvider });
    await openMenu();
    fireEvent.click(screen.getByRole("menuitem", { name: "Delete my account" }));
    const dialog = await screen.findByRole("alertdialog", { name: "Delete your account?" });
    expect(dialog.textContent).toContain("ada@example.com");
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByRole("textbox", { name: /Type the key/ })),
    );
  });
});
