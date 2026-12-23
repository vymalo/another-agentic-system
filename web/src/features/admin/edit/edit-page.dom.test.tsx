// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { decode, encode } from "cborg";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPlatformMe } from "@/lib/platform/access";
import { setRuntimeConfig } from "@/lib/runtime-config";
import { PLATFORM_SHARED } from "../../../../mock/platform-shared";
import { SECRET_KEYS } from "../../../../mock/platform-write";
import { AdminArea } from "../components/admin-area";
import { NEEDS_PICK_LINE, SHARED_GITOPS_LINE } from "../components/shared-detail";
import { SharedSection } from "../components/shared-section";
import { HIDDEN_LINE } from "./fields";
import { LEAVE_TITLE } from "./leave-guard";
import { CHANGED_LINE, CHOOSE_LINE, GONE_READ_ONLY_LINE, STATUS_ONLY_LINE } from "./notices";
import { NO_PICK_LINE } from "./secret-picker";

const address = vi.hoisted(() => ({ query: "", went: [] as string[] }));
vi.mock("next/navigation", () => ({
  useSearchParams: () => new URLSearchParams(address.query),
  useRouter: () => ({
    replace: (href: string) => address.went.push(href),
    push: (href: string) => address.went.push(href),
  }),
}));

const PLATFORM = "https://app.test";
const ALL = ["platform:agents.read", "platform:models.write", "platform:secrets.pick"];

type Model = (typeof PLATFORM_SHARED)["models"] extends (infer T)[] | undefined ? T : never;
let permissions = ALL;
let model: Model;
let etag = 1;
let sent: { ifMatch: string | null; body: Record<string, unknown> }[] = [];
/** What the next `PUT`s answer instead of saving. */
let refuse: { status: number; slug: string; more?: object } | null = null;

const cbor = (value: unknown, status = 200, headers: Record<string, string> = {}) =>
  new Response(new Uint8Array(encode(value)), {
    status,
    headers: { "Content-Type": "application/cbor", ...headers },
  });

async function answer(request: Request): Promise<Response> {
  const { pathname } = new URL(request.url);
  if (pathname === "/v1/me") return cbor({ permissions });
  if (pathname === "/v1/secret-keys") return cbor({ offerLabel: "offer", keys: SECRET_KEYS });
  if (request.method === "PUT") {
    sent.push({
      ifMatch: request.headers.get("If-Match"),
      body: decode(new Uint8Array(await request.arrayBuffer())),
    });
    if (refuse) {
      const { status, slug, more } = refuse;
      return cbor(
        { type: `urn:vymalo:agents:problem:${slug}`, status, detail: slug, ...more },
        status,
      );
    }
    etag += 1;
    model = { ...model, representation: { form: sent.at(-1)?.body ?? {} } };
    return cbor(model, 200, { ETag: `"${etag}"` });
  }
  return cbor(model, 200, { ETag: `"${etag}"` });
}

const form = () => (model.representation as { form: Record<string, unknown> }).form;
const theySave = (change: Record<string, unknown>) => {
  model = { ...model, representation: { form: { ...form(), ...change } } };
  etag += 1;
};

beforeEach(() => {
  permissions = ALL;
  model = structuredClone(PLATFORM_SHARED.models?.[0]) as Model;
  etag = 1;
  sent = [];
  refuse = null;
  address.went = [];
  setRuntimeConfig({ platformApiUrl: PLATFORM });
  resetPlatformMe();
  vi.stubGlobal("fetch", answer);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const open = (query = "name=gateway&edit") => {
  address.query = query;
  return render(
    <AdminArea section="models">
      <SharedSection slug="models" />
    </AdminArea>,
  );
};

const title = () => screen.findByRole("textbox", { name: "Title" }) as Promise<HTMLInputElement>;
const type = (field: HTMLElement, value: string) => fireEvent.change(field, { target: { value } });
const save = () => fireEvent.click(screen.getByRole("button", { name: "Save" }));

describe("who is offered the edit form", () => {
  it("offers Edit to a person with the write permission", async () => {
    open("name=gateway");
    expect((await screen.findByRole("link", { name: "Edit" })).getAttribute("href")).toBe(
      "/admin/models?name=gateway&edit",
    );
  });

  it("is the read-only page without it, at the edit address too", async () => {
    permissions = ["platform:agents.read", "platform:secrets.pick"];
    open();
    expect(await screen.findByText("Conditions")).toBeTruthy();
    expect(screen.queryByRole("link", { name: "Edit" })).toBeNull();
    expect(screen.queryByRole("textbox")).toBeNull();
  });

  it("is read only for what GitOps manages, with the reason", async () => {
    model = { ...model, managedBy: "gitops" };
    open();
    expect(await screen.findByText(SHARED_GITOPS_LINE)).toBeTruthy();
    expect(screen.queryByRole("textbox")).toBeNull();
  });

  it("is read only, and says why, for a model that names a Secret and a person who may not pick", async () => {
    permissions = ["platform:agents.read", "platform:models.write"];
    open();
    expect(await screen.findByText(NEEDS_PICK_LINE)).toBeTruthy();
    expect(screen.queryByRole("textbox")).toBeNull();
  });

  it("lets a person who may not pick edit a model that names no Secret, and offers no key", async () => {
    permissions = ["platform:agents.read", "platform:models.write"];
    model.representation = {
      form: { name: "gateway", title: "Gateway", baseUrl: { value: "https://a.example/v1" } },
    };
    open();
    await title();
    expect(screen.getByText(NO_PICK_LINE)).toBeTruthy();
    expect(screen.queryByRole("combobox")).toBeNull();
    expect(screen.queryByRole("radio")).toBeNull();
  });
});

describe("saving", () => {
  it("sends the whole form back with If-Match, members the page does not draw included", async () => {
    form().reasoningBudgets = { "coding-model": { low: 1 } };
    form().addedByANewerApi = { keep: true };
    open();
    type(await title(), "Renamed");
    save();
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]?.ifMatch).toBe('"1"');
    const before = PLATFORM_SHARED.models?.[0]?.representation as { form: object } | undefined;
    const read = before?.form;
    expect(sent[0]?.body).toStrictEqual({
      ...read,
      reasoningBudgets: { "coding-model": { low: 1 } },
      addedByANewerApi: { keep: true },
      title: "Renamed",
    });
    await waitFor(() => expect(address.went).toEqual(["/admin/models?name=gateway"]));
  });

  it("keeps a hidden credential off the screen and unchanged, and lets it be replaced whole", async () => {
    form().baseUrl = { value: "https://user:s3cret@a.example/v1" };
    const view = open();
    type(await title(), "Renamed");
    expect(screen.getByText(HIDDEN_LINE)).toBeTruthy();
    expect(view.container.innerHTML).not.toContain("s3cret");
    save();
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]?.body.baseUrl).toEqual({ value: "https://user:s3cret@a.example/v1" });
    cleanup();
    open();
    await title();
    fireEvent.click(screen.getByRole("button", { name: "Replace the address" }));
    type(screen.getByRole("textbox", { name: "Base URL" }), "https://b.example/v1");
    save();
    await waitFor(() => expect(sent).toHaveLength(2));
    expect(sent[1]?.body.baseUrl).toEqual({ value: "https://b.example/v1" });
  });

  it("has no field for a secret's value: a key is chosen by name", async () => {
    const view = open();
    await title();
    expect(view.container.querySelector("input[type=password]")).toBeNull();
    const key = screen.getByRole("combobox", { name: "API key" });
    expect([...key.querySelectorAll("option")].map((o) => o.textContent)).toEqual([
      "None",
      "agent-models / GATEWAY_API_KEY",
      "local-model / URL",
      "search-key / TOKEN",
      "vault / a key you name",
    ]);
    type(key, "open:vault");
    type(screen.getByRole("textbox", { name: "Name of the key in vault" }), "TOKEN");
    save();
    await waitFor(() => expect(sent[0]?.body.apiKey).toEqual({ secret: "vault", key: "TOKEN" }));
  });

  it("shows each 422 message at its field and the rest in a summary that takes the focus", async () => {
    refuse = {
      status: 422,
      slug: "validation",
      more: {
        errors: [
          { field: "title", message: "is 1 to 128 characters" },
          { field: "reasoning[x]", message: "at most 7 levels" },
        ],
      },
    };
    open();
    type(await title(), "kept");
    save();
    const summary = await screen.findByRole("alert");
    await waitFor(() => expect(document.activeElement).toBe(summary));
    expect(summary.textContent).toContain("reasoning[x]: at most 7 levels");
    const field = await title();
    expect(field.value).toBe("kept");
    expect(field.getAttribute("aria-invalid")).toBe("true");
    expect(screen.getByText("is 1 to 128 characters")).toBeTruthy();
  });

  it.each([
    [409, "managed-by-gitops", "managed-by-gitops"],
    [403, "forbidden", "You may not do this"],
    [401, "invalid-token", "Sign in"],
    [503, "unavailable", "cannot answer right now"],
    [502, "bad-gateway", "cannot be reached"],
  ])("keeps what was typed after a %i", async (status, slug, words) => {
    refuse = { status, slug };
    open();
    type(await title(), "kept");
    save();
    expect((await screen.findByRole("alert")).textContent).toContain(words);
    expect((await title()).value).toBe("kept");
    expect(sent).toHaveLength(1);
  });
});

describe("an answer that says nothing sure", () => {
  it.each([
    [502, "bad-gateway"],
    [500, "internal"],
    [200, "not-a-form"],
  ])("is not called unsaved (%i)", async (status, slug) => {
    refuse = { status, slug };
    open();
    type(await title(), "kept");
    save();
    const summary = await screen.findByRole("alert");
    expect(summary.textContent).toContain("It is not known whether this was saved.");
    expect(summary.textContent).toContain("Pressing Save again is safe");
    expect(summary.textContent).not.toContain("Not saved");
  });

  it("is called unsaved when the API surely refused", async () => {
    refuse = { status: 503, slug: "unavailable" };
    open();
    type(await title(), "kept");
    save();
    expect((await screen.findByRole("alert")).textContent).toContain("Not saved.");
  });
});

describe("a hidden address and a conflict", () => {
  it("never puts the old credential on the screen after loading a new version", async () => {
    form().baseUrl = { value: "https://user:s3cret@a.example/v1" };
    refuse = { status: 412, slug: "stale" };
    const view = open();
    await title();
    fireEvent.click(screen.getByRole("radio", { name: "From a Secret" }));
    theySave({ baseUrl: { value: "https://user:n3w@b.example/v1" } });
    save();
    fireEvent.click(await screen.findByRole("button", { name: /Load the new version/ }));
    await screen.findByText("Base URL: you both changed it");
    fireEvent.click(screen.getByRole("radio", { name: "Address" }));
    const drawn = () =>
      view.container.innerHTML +
      [...view.container.querySelectorAll("input")].map((i) => i.value).join(" ");
    expect(drawn()).not.toContain("s3cret");
    expect(drawn()).not.toContain("n3w");
    expect(screen.getByText(HIDDEN_LINE)).toBeTruthy();
  });
});

describe("a 412", () => {
  it("overwrites nothing, loses nothing, and lets the person choose field by field", async () => {
    refuse = { status: 412, slug: "stale" };
    open();
    type(await title(), "Mine");
    theySave({ title: "Theirs", models: ["new-model"] });
    save();
    expect(await screen.findByText(CHANGED_LINE)).toBeTruthy();
    expect((await title()).value).toBe("Mine");
    expect(screen.getByRole("button", { name: "Save" }).hasAttribute("disabled")).toBe(true);
    expect(sent).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: /Load the new version/ }));
    expect(await screen.findByText("Title: you both changed it")).toBeTruthy();
    expect((await title()).value).toBe("Mine");
    expect((screen.getByRole("textbox", { name: "Models" }) as HTMLTextAreaElement).value).toBe(
      "new-model",
    );
    // nobody has decided yet: neither is chosen, and nothing can be saved
    for (const name of ["Keep mine: Mine", "Take theirs: Theirs"]) {
      expect((screen.getByRole("radio", { name }) as HTMLInputElement).checked).toBe(false);
    }
    expect(screen.getByRole("button", { name: "Save" }).hasAttribute("disabled")).toBe(true);
    expect(screen.getByText(CHOOSE_LINE)).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: "Take theirs: Theirs" }));
    expect((await title()).value).toBe("Theirs");
    fireEvent.click(screen.getByRole("radio", { name: "Keep mine: Mine" }));
    refuse = null;
    save();
    await waitFor(() => expect(sent).toHaveLength(2));
    expect(sent[1]?.ifMatch).toBe('"2"');
    expect(sent[1]?.body).toMatchObject({ title: "Mine", models: ["new-model"] });
  });

  it("counts typing in the field again as keeping mine", async () => {
    refuse = { status: 412, slug: "stale" };
    open();
    type(await title(), "Mine");
    theySave({ title: "Theirs" });
    save();
    fireEvent.click(await screen.findByRole("button", { name: /Load the new version/ }));
    await screen.findByText("Title: you both changed it");
    type(await title(), "Mine again");
    const mine = screen.getByRole("radio", { name: "Keep mine: Mine again" }) as HTMLInputElement;
    expect(mine.checked).toBe(true);
    refuse = null;
    save();
    await waitFor(() => expect(sent[1]?.body.title).toBe("Mine again"));
  });

  it("says when only the status changed, and saves again only when asked", async () => {
    refuse = { status: 412, slug: "stale" };
    open();
    type(await title(), "Mine");
    etag += 1;
    save();
    fireEvent.click(await screen.findByRole("button", { name: /Load the new version/ }));
    expect(await screen.findByText(STATUS_ONLY_LINE)).toBeTruthy();
    expect(sent).toHaveLength(1);
    refuse = null;
    save();
    await waitFor(() => expect(sent[1]?.ifMatch).toBe('"2"'));
  });

  it("keeps the text on screen when it can no longer be changed", async () => {
    refuse = { status: 412, slug: "stale" };
    open();
    type(await title(), "Mine");
    model = { ...model, managedBy: "gitops" };
    save();
    fireEvent.click(await screen.findByRole("button", { name: /Load the new version/ }));
    expect(await screen.findByText(GONE_READ_ONLY_LINE)).toBeTruthy();
    expect((await title()).value).toBe("Mine");
    expect(screen.getByRole("button", { name: "Save" }).hasAttribute("disabled")).toBe(true);
  });
});

describe("leaving with changes", () => {
  it("asks for a link and for back, and stays when told to", async () => {
    open();
    type(await title(), "Mine");
    fireEvent.click(screen.getByRole("link", { name: "Cancel" }));
    expect(await screen.findByText(LEAVE_TITLE)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Stay" }));
    await waitFor(() => expect(screen.queryByText(LEAVE_TITLE)).toBeNull());
    window.history.back();
    expect(await screen.findByText(LEAVE_TITLE)).toBeTruthy();
    expect(address.went).toEqual([]);
  });

  it("holds the browser's own question for a reload", async () => {
    open();
    const field = await title();
    const unload = () => {
      const event = new Event("beforeunload", { cancelable: true });
      window.dispatchEvent(event);
      return event.defaultPrevented;
    };
    expect(unload()).toBe(false);
    type(field, "Mine");
    expect(unload()).toBe(true);
  });
});
