// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ApiAccountErased } from "@/lib/api/types";
import { navigation } from "@/lib/auth/navigation";

/*
 * The dialog that erases the person's own account (ADR 0098): what it says before anything is sent, what it refuses in
 * words, what it says when the erase went through, and that it leaves by signing out.
 */
const state = vi.hoisted(() => ({
  deleteAccount: vi.fn(),
  signOutNow: vi.fn(() => "browser" as "browser" | "edge" | "none"),
}));
vi.mock("@/lib/api/client", () => ({
  api: { deleteAccount: state.deleteAccount },
  problemMessage: (error: unknown) =>
    (error as { detail?: string })?.detail ?? "Something went wrong.",
}));
vi.mock("@/lib/api/session", () => ({ signOutNow: state.signOutNow }));

import { DeleteAccountDialog } from "./delete-account-dialog";

const USER = "ada@example.com";
const ANSWER: ApiAccountErased = {
  status: "erasing",
  threadsErased: 3,
  filesPending: 2,
  keptUntil: "2027-03-12T21:00:00Z",
  notErased: ["backups", "agent_store", "model_provider", "identity_provider"],
  identityNote: "Delete your account at the identity provider.",
};

const reply = (status: number, body: unknown) => ({
  data: status < 300 ? body : undefined,
  error: status < 300 ? undefined : body,
  response: { ok: status < 300, status },
});

const field = () => screen.getByRole("textbox", { name: /Type the key of your account/ });
const button = () => screen.getByRole("button", { name: "Delete my account" });

beforeEach(() => {
  state.deleteAccount.mockReset();
  state.signOutNow.mockReset();
  state.signOutNow.mockReturnValue("browser");
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("the dialog that deletes the account", () => {
  it("warns that it cannot be undone, says what goes and sends nothing until the key is typed", () => {
    render(<DeleteAccountDialog user={USER} onClose={vi.fn()} />);
    const dialog = screen.getByRole("alertdialog", { name: "Delete your account?" });
    expect(dialog.textContent).toContain("This cannot be undone.");
    expect(dialog.textContent).toContain("all your chats, with their files and share links");
    expect(dialog.textContent).toContain("Backups and your account at the identity provider");
    // true for a person who has none: the page cannot know whether this deployment offers cloud agents
    expect(dialog.textContent).toContain("any cloud agents you made");
    expect(button()).toHaveProperty("disabled", true);
    expect(state.deleteAccount).not.toHaveBeenCalled();
  });

  it("moves the focus to the field in the same commit that shows the dialog", async () => {
    let show: () => void = () => {};
    const Host = () => {
      const [on, setOn] = useState(false);
      show = () => setOn(true);
      return on ? <DeleteAccountDialog user={USER} onClose={vi.fn()} /> : null;
    };
    render(<Host />);
    // what the focus is the moment the field enters the DOM (a mutation callback runs before any passive effect)
    const seen = new Promise<Element | null>((resolve) => {
      const watch = new MutationObserver(() => {
        if (!document.querySelector("input")) return;
        watch.disconnect();
        resolve(document.activeElement);
      });
      watch.observe(document.body, { childList: true, subtree: true });
    });
    // outside act(), so React commits on its own schedule, as it does for a click in the app
    const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
    const was = env.IS_REACT_ACT_ENVIRONMENT;
    env.IS_REACT_ACT_ENVIRONMENT = false;
    try {
      show();
      expect(await seen).toBe(field());
    } finally {
      env.IS_REACT_ACT_ENVIRONMENT = was;
    }
  });

  it("sends the account and the confirmation as typed, trimmed and in lower case", async () => {
    state.deleteAccount.mockResolvedValue(reply(200, ANSWER));
    render(<DeleteAccountDialog user={USER} onClose={vi.fn()} />);
    fireEvent.change(field(), { target: { value: "  Ada@Example.com " } });
    fireEvent.click(button());
    await screen.findByRole("alertdialog", { name: "Your account is deleted" });
    expect(state.deleteAccount).toHaveBeenCalledWith({ account: USER, confirm: USER });
  });

  it("says a confirmation that is not the key, marks the field and puts the focus back in it", async () => {
    state.deleteAccount.mockResolvedValue(
      reply(400, { code: "confirmation_mismatch", detail: "the confirmation is not the key" }),
    );
    render(<DeleteAccountDialog user={USER} onClose={vi.fn()} />);
    fireEvent.change(field(), { target: { value: "someone@example.com" } });
    fireEvent.click(button());
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("That is not the key of your account. Nothing was erased.");
    expect(field().getAttribute("aria-invalid")).toBe("true");
    await waitFor(() => expect(document.activeElement).toBe(field()));
  });

  it("says that a job still works, in the words of the server, and offers to ask again", async () => {
    state.deleteAccount.mockResolvedValue(
      reply(409, { code: "account_busy", detail: "2 of your threads are working; stop them" }),
    );
    render(<DeleteAccountDialog user={USER} onClose={vi.fn()} />);
    fireEvent.change(field(), { target: { value: USER } });
    fireEvent.click(button());
    expect((await screen.findByRole("alert")).textContent).toBe(
      "2 of your threads are working; stop them",
    );
    expect(button()).toHaveProperty("disabled", false);
    expect(field().getAttribute("aria-invalid")).toBeNull();
  });

  it("says a blocked account in the words of the server, not as a missing role, and offers to ask again", async () => {
    const sentence = "this account is blocked; ask the operator of this deployment";
    state.deleteAccount.mockResolvedValue(reply(403, { code: "person_blocked", detail: sentence }));
    render(<DeleteAccountDialog user={USER} onClose={vi.fn()} />);
    fireEvent.change(field(), { target: { value: USER } });
    fireEvent.click(button());
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe(sentence);
    expect(alert.textContent).not.toContain("roles");
    expect(button()).toHaveProperty("disabled", false);
  });

  it("says that the cloud agents could not be deleted, that no data was erased, and offers to ask again", async () => {
    // the orchestrator's 503 for its cloud agent refusal `Unavailable`: it has no code, only its fixed detail
    state.deleteAccount.mockResolvedValue(reply(503, { detail: "the platform is unavailable" }));
    render(<DeleteAccountDialog user={USER} onClose={vi.fn()} />);
    fireEvent.change(field(), { target: { value: USER } });
    fireEvent.click(button());
    expect((await screen.findByRole("alert")).textContent).toBe(
      "Your cloud agents could not be deleted, so none of your chats or other data was erased. " +
        "Your schedules are stopped, and an agent already deleted stays deleted. Try again later.",
    );
    expect(button()).toHaveProperty("disabled", false);
  });

  it("does not say that no data was erased for another 503, which can come after a part was", async () => {
    state.deleteAccount.mockResolvedValue(reply(503, { detail: "storage is unavailable" }));
    render(<DeleteAccountDialog user={USER} onClose={vi.fn()} />);
    fireEvent.change(field(), { target: { value: USER } });
    fireEvent.click(button());
    expect((await screen.findByRole("alert")).textContent).toBe(
      "Could not delete the account: storage is unavailable",
    );
  });

  it("says a 403, a 404 and a failure of the network in words", async () => {
    render(<DeleteAccountDialog user={USER} onClose={vi.fn()} />);
    fireEvent.change(field(), { target: { value: USER } });
    state.deleteAccount.mockResolvedValueOnce(reply(403, { code: "forbidden" }));
    fireEvent.click(button());
    expect((await screen.findByRole("alert")).textContent).toBe(
      "Your roles do not let you delete your account.",
    );
    state.deleteAccount.mockResolvedValueOnce(reply(404, { title: "Not found" }));
    fireEvent.click(button());
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("no account"));
    state.deleteAccount.mockRejectedValueOnce(new Error("offline"));
    fireEvent.click(button());
    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).toContain("Could not delete"),
    );
  });

  it("shows what was erased, what was not and the operator's note, then signs out", async () => {
    state.deleteAccount.mockResolvedValue(reply(200, ANSWER));
    render(<DeleteAccountDialog user={USER} onClose={vi.fn()} />);
    fireEvent.change(field(), { target: { value: USER } });
    fireEvent.click(button());
    const done = await screen.findByRole("alertdialog", { name: "Your account is deleted" });
    expect(done.textContent).toContain("3 chats were erased.");
    expect(done.textContent).toContain("The files of 2 chats are still being erased.");
    expect(done.textContent).toContain("kept until 2027-03-12");
    for (const line of [
      "Backups of the service",
      "its own store of its context",
      "model provider saw",
      "Your account at the identity provider.",
      "Delete your account at the identity provider.",
    ]) {
      expect(done.textContent).toContain(line);
    }
    // the key typed is not in the page any more
    expect(document.querySelector("input")).toBeNull();
    const out = screen.getByRole("button", { name: "Sign out" });
    await waitFor(() => expect(document.activeElement).toBe(out));
    fireEvent.click(out);
    expect(state.signOutNow).toHaveBeenCalledTimes(1);
  });

  it("goes to the start page when there is no sign-in to end", async () => {
    state.signOutNow.mockReturnValue("none");
    const go = vi.spyOn(navigation, "go").mockImplementation(() => {});
    state.deleteAccount.mockResolvedValue(reply(200, { ...ANSWER, keptUntil: undefined }));
    render(<DeleteAccountDialog user={USER} onClose={vi.fn()} />);
    fireEvent.change(field(), { target: { value: USER } });
    fireEvent.click(button());
    fireEvent.keyDown(await screen.findByRole("button", { name: "Sign out" }), { key: "Escape" });
    await waitFor(() => expect(go).toHaveBeenCalledWith("/"));
  });

  it("closes on Cancel and sends nothing", () => {
    const onClose = vi.fn();
    render(<DeleteAccountDialog user={USER} onClose={onClose} />);
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onClose).toHaveBeenCalled();
    expect(state.deleteAccount).not.toHaveBeenCalled();
  });
});
