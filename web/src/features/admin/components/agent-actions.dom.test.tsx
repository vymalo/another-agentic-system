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
import {
  AgentDetail,
  DELETING_LINE,
  SAVING_LINE,
  STOPPED_LINE,
  SUSPENDING_LINE,
} from "./agent-detail";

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
/** What the next reads of the agent answer instead of it. */
let readFails: { status: number; slug: string } | "no-answer" | null = null;
/** The operator writes the status again before every write reaches the API. */
let moving = false;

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
  if (request.method === "GET") {
    if (readFails === "no-answer") throw new TypeError("network");
    if (!readFails) return one();
    const { status, slug } = readFails;
    return cbor({ type: `urn:vymalo:agents:problem:${slug}`, status, detail: slug }, status);
  }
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
  if (moving) statusMoves();
  // as the API does: the write names the version it was made on
  if (request.headers.get("If-Match") !== `"${version}"`) {
    const stale = { type: "urn:vymalo:agents:problem:stale", status: 412, detail: "read it again" };
    return cbor(stale, 412);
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
  readFails = null;
  moving = false;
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

/** The operator writes the agent's status: its tag moves, and what it says does not. */
function statusMoves() {
  version += 1;
  const conditions = [
    {
      type: "Ready",
      status: "False" as const,
      reason: "Waiting",
      message: "",
      lastTransitionTime: "",
    },
  ];
  agent = { ...agent, state: "blocked", conditions, status: { conditions } };
}
/** Somebody else saves: the tag moves, and so does what the person's page was built from. */
function theySave(rest: Partial<Agent>) {
  version += 1;
  agent = { ...agent, ...rest };
}
const matches = () => sent.map((one) => one.headers.get("If-Match"));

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

  const WHY = "the model endpoint it names does not exist";
  const blocked = (runtimeReason: string, phase: string): Partial<Agent> => ({
    suspend: true,
    state: "blocked",
    conditions: [
      { type: "Ready", status: "False", reason: "ConfigInvalid", message: WHY },
      { type: "RuntimeReady", status: "False", reason: runtimeReason, message: "" },
    ].map((c) => ({ ...c, status: "False" as const, lastTransitionTime: "2026-11-14T10:00:00Z" })),
    status: { runtime: { phase } },
  });

  it.each([
    ["refused settings", "Suspended"],
    ["a name held by another object", "NameConflict"],
  ])("says a blocked agent is stopped, and why it is blocked: %s", async (_, reason) => {
    agent = withForm({ ...FORM, suspend: true }, blocked(reason, "Suspended"));
    await open();
    expect(await screen.findByText(STOPPED_LINE)).toBeTruthy();
    expect(screen.getAllByText(WHY).length).toBeGreaterThan(0);
    expect(screen.queryByText(SUSPENDING_LINE)).toBeNull();
    expect(screen.queryByRole("button", { name: "Read again" })).toBeNull();
  });

  it("says suspend is not done while the status does not say the agent is stopped", async () => {
    agent = withForm({ ...FORM, suspend: true }, blocked("Degraded", "Degraded"));
    await open();
    expect(await screen.findByText(SUSPENDING_LINE)).toBeTruthy();
    expect(screen.queryByText(STOPPED_LINE)).toBeNull();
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

/** Opens the question of one of the two writes, and answers the dialog's button for it. */
const question = async (name: "Suspend" | "Delete") => {
  await open();
  fireEvent.click(await screen.findByRole("button", { name }));
  if (name === "Delete") typeName("chat");
  return confirm(name);
};

describe("when only the status moved since the page read the agent", () => {
  it("suspends with one press, on the new tag, with the same body", async () => {
    const go = await question("Suspend");
    statusMoves();
    fireEvent.click(go);
    expect(await screen.findByRole("button", { name: "Resume" })).toBeTruthy();
    expect(matches()).toEqual(['"7"', '"8"']);
    expect(sent[1]?.body).toStrictEqual(sent[0]?.body);
    expect(screen.queryByText(CHANGED_SINCE_LINE)).toBeNull();
  });

  it("resumes with one press", async () => {
    agent = withForm({ ...FORM, suspend: true }, { suspend: true, state: "suspended" });
    await open();
    const resume = await screen.findByRole("button", { name: "Resume" });
    statusMoves();
    fireEvent.click(resume);
    expect(await screen.findByRole("button", { name: "Suspend" })).toBeTruthy();
    expect(matches()).toEqual(['"7"', '"8"']);
  });

  it("deletes with one press", async () => {
    const go = await question("Delete");
    statusMoves();
    fireEvent.click(go);
    await waitFor(() => expect(address.went).toEqual(["/admin"]));
    expect(matches()).toEqual(['"7"', '"8"']);
  });

  it.each(["Suspend", "Delete"] as const)(
    "stops after three tries of %s while the tag keeps moving",
    async (name) => {
      const go = await question(name);
      moving = true;
      fireEvent.click(go);
      expect(await screen.findByText(CHANGED_SINCE_LINE)).toBeTruthy();
      expect(matches()).toEqual(['"7"', '"8"', '"9"']);
      expect((await confirm(name)).disabled).toBe(true);
      expect(address.went).toEqual([]);
    },
  );
});

describe("what stays the person's to decide", () => {
  const changes: [string, () => Partial<Agent>][] = [
    ["the form", () => ({ ...withForm({ ...FORM, title: "Theirs" }) })],
    [
      "the deployment's part",
      () => ({ representation: { form: { form: FORM, deployment: { model: "other" } } } }),
    ],
    ["who manages it", () => ({ managedBy: "gitops" })],
    ["that it is being deleted", () => ({ deleting: true })],
    [
      "that no form says it",
      () => ({ representation: { yamlOnly: [{ object: "a", path: "b", reason: "c" }] } }),
    ],
  ];

  for (const name of ["Suspend", "Delete"] as const) {
    it.each(changes)(`writes no ${name} over a change of %s`, async (_, change) => {
      const go = await question(name);
      theySave(change());
      fireEvent.click(go);
      await waitFor(() => expect(sent).toHaveLength(1));
      await new Promise((done) => setTimeout(done, 20));
      expect(matches()).toEqual(['"7"']);
      expect(address.went).toEqual([]);
    });

    it.each([
      ["finds no agent", { status: 404, slug: "not-found" }],
      ["is refused", { status: 403, slug: "forbidden" }],
      ["fails", { status: 500, slug: "internal" }],
      ["gets no answer", "no-answer"],
    ] as const)(`writes no ${name} when the read again %s`, async (_, failure) => {
      const go = await question(name);
      statusMoves();
      readFails = failure;
      fireEvent.click(go);
      await waitFor(() => expect(sent).toHaveLength(1));
      await new Promise((done) => setTimeout(done, 20));
      expect(matches()).toEqual(['"7"']);
      expect(address.went).toEqual([]);
    });
  }

  it("compares a delete with the agent the question was about, not with a later read", async () => {
    agent = withForm(FORM, { state: "saving" });
    const go = await question("Delete");
    theySave(withForm({ ...FORM, title: "Theirs" }, { title: "Theirs" }));
    // the page reads again behind the open dialog
    fireEvent.click(screen.getByText("Read again"));
    await screen.findByText("Theirs", { selector: "h2" });
    fireEvent.click(go);
    expect(await screen.findByText(CHANGED_SINCE_LINE)).toBeTruthy();
    expect(matches()).toEqual(['"7"']);
    expect(address.went).toEqual([]);
  });
});
