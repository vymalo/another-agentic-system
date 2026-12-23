// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { decode, encode } from "cborg";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPlatformMe } from "@/lib/platform/access";
import type { AgentDetail as Agent } from "@/lib/platform/types";
import { setRuntimeConfig } from "@/lib/runtime-config";
import { detailOf, PLATFORM_AGENTS } from "../../../../mock/platform";
import { WRITE_WORDS } from "../edit/notices";
import { AdminArea } from "./admin-area";
import {
  CHANGED_SINCE_LINE,
  KEPT_LINE,
  NEEDS_PICK_LINE,
  NO_FORM_LINE,
  SUSPEND_LINES,
  UNKNOWN_DATA_LINE,
} from "./agent-actions";
import { AgentDetail, DELETING_LINE, SAVING_LINE, SUSPENDING_LINE } from "./agent-detail";

const address = vi.hoisted(() => ({ went: [] as string[] }));
vi.mock("next/navigation", () => ({
  useSearchParams: () => new URLSearchParams("name=chat"),
  useRouter: () => ({ replace: (href: string) => address.went.push(href) }),
}));

const WRITE = ["platform:agents.read", "platform:agents.write"];
/** A form with what the page never draws, members it does not know among them. */
const FORM = {
  name: "chat",
  title: "Chat",
  description: null,
  tags: [],
  suspend: false,
  model: { endpoint: "gateway", model: "a-model", extraBody: { nested: [1, 2.5, "x", null] } },
  toolServers: ["search"],
  audience: null,
  somethingNew: { kept: true },
  agent: { kind: "folder", files: { "instructions.md": "Be brief.\n" } },
};

let agent: Agent;
let version = 7;
let permissions = WRITE;
let sent: { method: string; path: string; headers: Headers; body?: unknown }[] = [];
type Refuse = { status: number; slug: string; detail: string } | "no-answer";
let refuse: Refuse | null = null;
let deleteStatus = 204;

const base = () => PLATFORM_AGENTS.find((a) => a.name === "chat") as (typeof PLATFORM_AGENTS)[0];
const cbor = (value: unknown, status = 200, headers: Record<string, string> = {}) =>
  new Response(new Uint8Array(encode(value)), {
    status,
    headers: { "Content-Type": "application/cbor", ...headers },
  });
const one = (status = 200) => cbor(agent, status, { ETag: `"${version}"` });

async function answer(request: Request): Promise<Response> {
  const { pathname } = new URL(request.url);
  if (pathname === "/v1/me") return cbor({ permissions });
  if (request.method === "GET") return one();
  const body =
    request.method === "PUT"
      ? (decode(new Uint8Array(await request.arrayBuffer())) as typeof FORM)
      : undefined;
  sent.push({ method: request.method, path: pathname, headers: request.headers, body });
  if (refuse === "no-answer") throw new TypeError("network");
  if (refuse) {
    const { status, slug, detail } = refuse;
    return cbor({ type: `urn:vymalo:agents:problem:${slug}`, status, detail }, status);
  }
  version += 1;
  if (body) {
    agent = {
      ...agent,
      suspend: body.suspend,
      state: "saving",
      representation: { form: { form: body } },
    };
    return one();
  }
  if (deleteStatus === 202) agent = { ...agent, state: "deleting", deleting: true };
  return deleteStatus === 202 ? one(202) : new Response(null, { status: 204 });
}

const withForm = (form: object, rest: Partial<Agent> = {}): Agent => ({
  ...detailOf(base()),
  representation: { form: { form, deployment: {} } },
  ...rest,
});

beforeEach(() => {
  agent = withForm(FORM);
  version = 7;
  permissions = WRITE;
  sent = [];
  refuse = null;
  deleteStatus = 204;
  address.went = [];
  setRuntimeConfig({ platformApiUrl: "https://app.test" });
  resetPlatformMe();
  vi.stubGlobal("fetch", answer);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const open = async () => {
  render(
    <AdminArea>
      <AgentDetail />
    </AdminArea>,
  );
  await screen.findByRole("heading", { name: "Chat" });
};
const button = (name: string) => screen.getByRole("button", { name });
const absent = (name: string) => expect(screen.queryByRole("button", { name })).toBeNull();
const press = (name: string) => fireEvent.click(button(name));
const typeName = (value: string) =>
  fireEvent.change(screen.getByRole("textbox"), { target: { value } });
/** The dialog's button of the same words as the page's. */
const confirm = async (name: string) => {
  const dialog = await screen.findByRole("alertdialog");
  const found = [...dialog.querySelectorAll("button")].find((b) => b.textContent === name);
  if (!found) throw new Error(`no ${name} in the dialog`);
  return found;
};

describe("what an agent's page offers", () => {
  it("offers nothing without platform:agents.write", async () => {
    permissions = ["platform:agents.read"];
    await open();
    absent("Suspend");
    absent("Delete");
  });

  it.each([
    ["GitOps manages", { managedBy: "gitops" }],
    ["being deleted", { deleting: true, state: "deleting" }],
  ] as const)("offers nothing on an agent %s", async (_, rest) => {
    agent = withForm(FORM, rest);
    await open();
    await new Promise((done) => setTimeout(done, 20));
    absent("Suspend");
    absent("Delete");
  });

  it("offers delete alone on an agent with no form, and says why", async () => {
    agent = {
      ...agent,
      representation: {
        yamlOnly: [{ object: "AgentService", path: "spec.release", reason: "no form says it" }],
      },
    };
    await open();
    expect(await screen.findByText(NO_FORM_LINE)).toBeTruthy();
    absent("Suspend");
    press("Delete");
    expect(await screen.findByText(UNKNOWN_DATA_LINE)).toBeTruthy();
    expect(screen.queryByText(KEPT_LINE)).toBeNull();
  });

  it.each([
    [
      "a coder's key",
      { agent: { kind: "coder", github: { privateKey: { secret: "a", key: "b" } } } },
    ],
    ["references", { agent: { kind: "coder", references: { secret: { secret: "a", key: "b" } } } }],
    [
      "a variable",
      { agent: { kind: "a2a", env: [{ name: "X", secret: { secret: "a", key: "b" } }] } },
    ],
    ["a signing key", { a2aCardSigning: { key: { secret: "a", key: "b" } } }],
  ])("needs platform:secrets.pick to suspend an agent that names %s", async (_, part) => {
    agent = withForm({ ...FORM, ...part });
    await open();
    expect(await screen.findByText(NEEDS_PICK_LINE)).toBeTruthy();
    absent("Suspend");
    expect(button("Delete")).toBeTruthy();
  });
});

describe("suspend and resume", () => {
  it("asks first, and sends the whole form back with suspend set, on the version read", async () => {
    await open();
    fireEvent.click(await screen.findByRole("button", { name: "Suspend" }));
    for (const line of SUSPEND_LINES) expect(await screen.findByText(line)).toBeTruthy();
    press("Keep it running");
    expect(sent).toEqual([]);
    press("Suspend");
    fireEvent.click(await confirm("Suspend"));
    expect(await screen.findByRole("button", { name: "Resume" })).toBeTruthy();
    expect(sent).toHaveLength(1);
    expect([sent[0]?.method, sent[0]?.path]).toEqual(["PUT", "/v1/agents/chat"]);
    expect(sent[0]?.headers.get("If-Match")).toBe('"7"');
    expect(sent[0]?.body).toStrictEqual({ ...FORM, suspend: true });
    // the API says it is saved and not acted on: nothing claims it is suspended
    expect(screen.getByText(SAVING_LINE)).toBeTruthy();
    agent = { ...agent, state: "blocked" };
    press("Read again");
    expect(await screen.findByText(SUSPENDING_LINE)).toBeTruthy();
  });

  it("resumes without a question", async () => {
    agent = withForm({ ...FORM, suspend: true }, { suspend: true, state: "suspended" });
    await open();
    fireEvent.click(await screen.findByRole("button", { name: "Resume" }));
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(sent[0]?.body).toStrictEqual({ ...FORM, suspend: false });
    expect(await screen.findByRole("button", { name: "Suspend" })).toBeTruthy();
  });

  it("writes nothing over a change, loads it, and asks again", async () => {
    await open();
    fireEvent.click(await screen.findByRole("button", { name: "Suspend" }));
    refuse = { status: 412, slug: "stale", detail: "read it again" };
    version = 9;
    agent = withForm({ ...FORM, title: "Theirs" }, { title: "Theirs" });
    fireEvent.click(await confirm("Suspend"));
    expect(await screen.findByText(CHANGED_SINCE_LINE)).toBeTruthy();
    expect(screen.getByText(WRITE_WORDS.suspend.refused)).toBeTruthy();
    expect((await confirm("Suspend")).disabled).toBe(true);
    press("Keep it running");
    refuse = null;
    expect(await screen.findByRole("heading", { name: "Theirs" })).toBeTruthy();
    press("Suspend");
    fireEvent.click(await confirm("Suspend"));
    await waitFor(() => expect(sent).toHaveLength(2));
    expect(sent[1]?.headers.get("If-Match")).toBe('"9"');
    expect(sent[1]?.body).toStrictEqual({ ...FORM, title: "Theirs", suspend: true });
  });

  it("never calls a save with no answer not done", async () => {
    await open();
    fireEvent.click(await screen.findByRole("button", { name: "Suspend" }));
    refuse = "no-answer";
    fireEvent.click(await confirm("Suspend"));
    expect(await screen.findByText(WRITE_WORDS.suspend.unsure)).toBeTruthy();
    expect(screen.queryByText(WRITE_WORDS.suspend.refused)).toBeNull();
  });
});

describe("deleting an agent", () => {
  const ask = async (typed: string) => {
    await open();
    fireEvent.click(await screen.findByRole("button", { name: "Delete" }));
    expect(await screen.findByText(KEPT_LINE)).toBeTruthy();
    typeName(typed);
    return confirm("Delete");
  };

  it("needs the name, deletes the version read, and goes to the list", async () => {
    expect((await ask("cha")).disabled).toBe(true);
    typeName("chat");
    fireEvent.click(await confirm("Delete"));
    await waitFor(() => expect(address.went).toEqual(["/admin"]));
    expect([sent[0]?.method, sent[0]?.path]).toEqual(["DELETE", "/v1/agents/chat"]);
    expect(sent[0]?.headers.get("If-Match")).toBe('"7"');
  });

  it("stays on an agent that is not released yet, and says so", async () => {
    deleteStatus = 202;
    fireEvent.click(await ask("chat"));
    expect(await screen.findByText(DELETING_LINE)).toBeTruthy();
    expect(address.went).toEqual([]);
    absent("Delete");
    absent("Suspend");
  });

  it("says when another change came first, and waits to be asked again", async () => {
    const go = await ask("chat");
    refuse = { status: 412, slug: "stale", detail: "read it again" };
    fireEvent.click(go);
    expect(await screen.findByText(CHANGED_SINCE_LINE)).toBeTruthy();
    expect((await confirm("Delete")).disabled).toBe(true);
    expect(address.went).toEqual([]);
  });

  it("never calls a delete with no answer not done", async () => {
    const go = await ask("chat");
    refuse = "no-answer";
    fireEvent.click(go);
    expect(await screen.findByText(WRITE_WORDS.delete.unsure)).toBeTruthy();
  });
});
