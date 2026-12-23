// @vitest-environment jsdom
import { onlineManager } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { decode, encode } from "cborg";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPlatformMe } from "@/lib/platform/access";
import { setRuntimeConfig } from "@/lib/runtime-config";
import { PLATFORM_SHARED } from "../../../../mock/platform-shared";
import { AdminArea } from "../components/admin-area";
import { SharedSection } from "../components/shared-section";
import { DELETE_STALE_LINE } from "./delete-button";
import { BAD_NAME_LINE } from "./edit-page";
import { WRITE_WORDS } from "./notices";

const address = vi.hoisted(() => ({ query: "", went: [] as string[] }));
vi.mock("next/navigation", () => ({
  useSearchParams: () => new URLSearchParams(address.query),
  useRouter: () => ({ replace: (href: string) => address.went.push(href) }),
}));

const WRITE = ["platform:agents.read", "platform:models.write"];
const model = PLATFORM_SHARED.models?.[0];
let permissions = WRITE;
let version = 7;
let reads = 0;
let sent: { method: string; path: string; headers: Headers; body?: unknown }[] = [];
let refuse: { status: number; slug: string; detail: string; agents?: string[] } | null = null;

const cbor = (value: unknown, status = 200, headers: Record<string, string> = {}) =>
  new Response(new Uint8Array(encode(value)), {
    status,
    headers: { "Content-Type": "application/cbor", ...headers },
  });

async function answer(request: Request): Promise<Response> {
  const { pathname } = new URL(request.url);
  if (pathname === "/v1/me") return cbor({ permissions });
  if (request.method !== "GET") {
    const body =
      request.method === "PUT" ? decode(new Uint8Array(await request.arrayBuffer())) : undefined;
    sent.push({ method: request.method, path: pathname, headers: request.headers, body });
    if (refuse) {
      const { status, slug, ...more } = refuse;
      return cbor({ type: `urn:vymalo:agents:problem:${slug}`, status, ...more }, status);
    }
    if (request.method === "DELETE") return new Response(null, { status: 204 });
    return cbor({ ...model, name: "new-one" }, 201, { ETag: '"1"' });
  }
  if (pathname === "/v1/models") return cbor({ models: [model] });
  reads += 1;
  return cbor(model, 200, { ETag: `"${version}"` });
}

beforeEach(() => {
  permissions = WRITE;
  version = 7;
  reads = 0;
  sent = [];
  refuse = null;
  address.went = [];
  setRuntimeConfig({ platformApiUrl: "https://app.test" });
  resetPlatformMe();
  vi.stubGlobal("fetch", answer);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const open = (query: string) => {
  address.query = query;
  render(
    <AdminArea section="models">
      <SharedSection slug="models" />
    </AdminArea>,
  );
};
const type = (name: string, value: string) =>
  fireEvent.change(screen.getByRole("textbox", { name }), { target: { value } });
const press = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

describe("a new model", () => {
  const fill = async (name: string) => {
    open("new");
    await screen.findByRole("textbox", { name: "Name" });
    type("Name", name);
    type("Title", "New one");
    type("Base URL", "https://a.example/v1");
    type("Models", "a\n\nb");
    press("Save");
  };

  it("is offered only with the write permission", async () => {
    open("");
    expect((await screen.findByRole("link", { name: "New model" })).getAttribute("href")).toBe(
      "/admin/models?new",
    );
    cleanup();
    resetPlatformMe();
    permissions = ["platform:agents.read"];
    open("new");
    expect(await screen.findByRole("link", { name: /gateway/i })).toBeTruthy();
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.queryByRole("link", { name: "New model" })).toBeNull();
  });

  it("is put only if the name is free, without a key when none is picked", async () => {
    await fill("new-one");
    await waitFor(() => expect(address.went).toEqual(["/admin/models?name=new-one"]));
    expect(sent[0]?.path).toBe("/v1/models/new-one");
    expect(sent[0]?.headers.get("If-None-Match")).toBe("*");
    expect(sent[0]?.headers.get("If-Match")).toBeNull();
    expect(sent[0]?.body).toEqual({
      name: "new-one",
      title: "New one",
      baseUrl: { value: "https://a.example/v1" },
      models: ["a", "b"],
    });
  });

  it("never puts a name that is no name into a path", async () => {
    await fill("../agents/x");
    expect(await screen.findByText(BAD_NAME_LINE)).toBeTruthy();
    expect(screen.getByRole("alert").textContent).toContain("Not saved.");
    expect(sent).toEqual([]);
  });

  it("shows that the name is taken, and keeps the form", async () => {
    refuse = { status: 409, slug: "already-exists", detail: "model new-one already exists" };
    await fill("new-one");
    expect((await screen.findByRole("alert")).textContent).toContain("already exists");
    expect((screen.getByRole("textbox", { name: "Title" }) as HTMLInputElement).value).toBe(
      "New one",
    );
  });

  it("does not call a create with no sure answer unsaved", async () => {
    refuse = { status: 502, slug: "bad-gateway", detail: "no" };
    await fill("new-one");
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain(WRITE_WORDS.create.unsure);
    expect(alert.textContent).toContain(WRITE_WORDS.create.again);
  });
});

describe("deleting a model", () => {
  const confirm = () =>
    screen
      .getAllByRole("button", { name: "Delete" })
      .find((b) => b.getAttribute("type") === "submit") as HTMLButtonElement;
  const ask = async () => {
    open("name=gateway");
    fireEvent.click(await screen.findByRole("button", { name: "Delete" }));
    await screen.findByRole("alertdialog");
  };
  const deleteIt = async () => {
    await ask();
    type("Type gateway to confirm", "gateway");
    fireEvent.click(confirm());
  };

  it("asks for the name, then deletes the version that was read", async () => {
    await ask();
    expect(confirm().disabled).toBe(true);
    type("Type gateway to confirm", "gatewa");
    expect(confirm().disabled).toBe(true);
    type("Type gateway to confirm", "gateway");
    fireEvent.click(confirm());
    await waitFor(() => expect(address.went).toEqual(["/admin/models"]));
    expect([sent[0]?.method, sent[0]?.headers.get("If-Match")]).toEqual(["DELETE", '"7"']);
  });

  it.each([
    [409, "referenced", "still used by coder", "still used by coder"],
    [412, "stale", "read it again", DELETE_STALE_LINE],
    [403, "forbidden", "no", "You may not do this"],
    [404, "not-found", "gone", "not there any more"],
  ])("shows a %i and stays", async (status, slug, detail, words) => {
    refuse = { status, slug, detail, ...(status === 409 ? { agents: ["coder"] } : {}) };
    await deleteIt();
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain(WRITE_WORDS.delete.refused);
    expect(alert.textContent).toContain(words);
    if (status === 409) expect(alert.querySelector("a")?.textContent).toBe("coder");
    expect(address.went).toEqual([]);
    expect(sent).toHaveLength(1);
  });

  it("does not call a delete with no sure answer undone", async () => {
    refuse = { status: 502, slug: "bad-gateway", detail: "no" };
    await deleteIt();
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain(WRITE_WORDS.delete.unsure);
    expect(alert.textContent).toContain(WRITE_WORDS.delete.again);
    expect(alert.textContent).not.toContain("Not deleted");
  });

  it("deletes the version the dialog was opened on, whatever is read behind it", async () => {
    await ask();
    type("Type gateway to confirm", "gateway");
    version = 8;
    const before = reads;
    onlineManager.setOnline(false);
    onlineManager.setOnline(true);
    await waitFor(() => expect(reads).toBeGreaterThan(before));
    await new Promise((done) => setTimeout(done, 20));
    fireEvent.click(confirm());
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]?.headers.get("If-Match")).toBe('"7"');
    onlineManager.setOnline(true);
  });

  it("does not delete after a stale answer until it is opened again", async () => {
    refuse = { status: 412, slug: "stale", detail: "read it again" };
    version = 7;
    await ask();
    type("Type gateway to confirm", "gateway");
    version = 8;
    fireEvent.click(confirm());
    await screen.findByText(DELETE_STALE_LINE);
    await waitFor(() => expect(reads).toBeGreaterThan(1));
    expect(confirm().disabled).toBe(true);
    fireEvent.submit(confirm().closest("form") as HTMLFormElement);
    expect(sent).toHaveLength(1);
    refuse = null;
    press("Keep it");
    fireEvent.click(await screen.findByRole("button", { name: "Delete" }));
    type("Type gateway to confirm", "gateway");
    fireEvent.click(confirm());
    await waitFor(() => expect(sent[1]?.headers.get("If-Match")).toBe('"8"'));
  });

  it("is not offered without the permission", async () => {
    permissions = ["platform:agents.read"];
    open("name=gateway");
    await screen.findByText("Conditions");
    expect(screen.queryByRole("button", { name: "Delete" })).toBeNull();
  });
});
