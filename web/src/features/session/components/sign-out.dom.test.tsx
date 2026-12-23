// @vitest-environment jsdom
import "fake-indexeddb/auto";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import Dexie from "dexie";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { setBrowserAuth } from "@/lib/auth/config";
import { authDb, closeAuthDb } from "@/lib/auth/db";
import { navigation } from "@/lib/auth/navigation";
import { isSigningOut } from "@/lib/auth/sign-out";
import { SignOutButton } from "./account-menu";
import { SignOut } from "./sign-out";

/*
 * A browser whose sign-in data cannot be cleared (IndexedDB refuses the transaction): the person is told,
 * is not left with a dead button, and can try again.
 */
const FAILED = /Could not clear the sign-in data kept in this browser/;

let go: ReturnType<typeof vi.spyOn>;
beforeEach(async () => {
  setBrowserAuth({ issuer: "https://id.example", clientId: "web", scope: "openid" });
  // the issuer is not reachable, so nothing is revoked: the clearing is what these tests are about
  vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new TypeError("offline")));
  go = vi.spyOn(navigation, "go").mockImplementation(() => {});
  await authDb().open();
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  closeAuthDb();
  setBrowserAuth(undefined);
});

const refuseOnce = () =>
  vi
    .spyOn(Dexie.prototype, "transaction")
    .mockImplementationOnce(() => Promise.reject(new Error("quota")) as never);

// one page load for the whole file: a sign-out that succeeds leaves it, so the retry is the last thing done
describe("signing out of a browser that keeps its data", () => {
  async function failOn(control: ReactElement) {
    refuseOnce();
    render(control, { wrapper: TooltipProvider });
    const button = await screen.findByRole("button", { name: "Sign out" });
    fireEvent.click(button);
    expect((await screen.findByRole("alert")).textContent).toMatch(FAILED);
    await waitFor(() => expect((button as HTMLButtonElement).disabled).toBe(false));
    // nothing has left the page, and a new sign-in is not held back for good
    expect(go).not.toHaveBeenCalled();
    expect(isSigningOut()).toBe(false);
    return button;
  }

  it("says so beside the button of its own, which can be pressed again", async () => {
    await failOn(<SignOutButton />);
  });

  it("says so on the sign-out page, and signs out when tried again", async () => {
    const button = await failOn(<SignOut />);
    fireEvent.click(button);
    await waitFor(() => expect(go).toHaveBeenCalledWith("/"));
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
