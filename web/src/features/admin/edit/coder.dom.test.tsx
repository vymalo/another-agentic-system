// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { decode, encode } from "cborg";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPlatformMe } from "@/lib/platform/access";
import { setRuntimeConfig } from "@/lib/runtime-config";
import { AdminArea } from "../components/admin-area";
import { AgentDetail } from "../components/agent-detail";
import { AgentsList } from "../components/agents-list";
import { STATUS_ONLY_LINE } from "./notices";

const address = vi.hoisted(() => ({ query: "", went: [] as string[] }));
vi.mock("next/navigation", () => ({
  useSearchParams: () => new URLSearchParams(address.query),
  useRouter: () => ({ replace: (href: string) => address.went.push(href) }),
}));

const READ = "platform:agents.read";
const WRITE = "platform:agents.write";
const PICK = "platform:secrets.pick";
const KEY = { secret: "github-app", key: "private-key" };

/** A coder's form with what the page draws and what it does not. */
const CODER = () => ({
  name: "builder",
  title: "Builder",
  description: null,
  tags: ["code"],
  owner: "team",
  suspend: false,
  model: { endpoint: "gateway", model: "a-model", extraBody: { nested: [1, "x"] } },
  toolServers: ["search"],
  allowInsecureHttp: false,
  image: null,
  audience: ["agent.use:builder"],
  somethingNew: { kept: true },
  agent: {
    kind: "coder",
    github: { appId: "Iv1.abc", privateKey: KEY, owners: ["vymalo"] },
    createRepoOwners: [],
    workers: null,
    prDraft: true,
    opencodeModel: null,
  },
});

type Form = Record<string, unknown>;
let permissions: string[] = [];
let form: Form = {};
let kind = "coder";
let version = 1;
let classes: string[] = ["standard"];
let defaults: Record<string, unknown> = {};
let asked: string[] = [];
let sent: { headers: Headers; body: Form }[] = [];
let refusal: Record<string, unknown> | null = null;

const cbor = (value: unknown, status = 200, etag = `"${version}"`) =>
  new Response(new Uint8Array(encode(value)), {
    status,
    headers: { "Content-Type": "application/cbor", ETag: etag },
  });
const agent = () => ({
  name: "builder",
  title: "Builder",
  kind,
  state: "ready",
  suspend: false,
  deleting: false,
  managedBy: "dashboard",
  tags: [],
  audience: null,
  conditions: [],
  representation: { form: { deployment: {}, form } },
});

async function answer(request: Request): Promise<Response> {
  const { pathname } = new URL(request.url);
  asked.push(pathname);
  if (pathname === "/v1/me") return cbor({ permissions });
  if (pathname === "/v1/info") {
    const rest = { version: "1", namespace: "agents", offerLabel: "x", reasoningEfforts: [] };
    return cbor({
      ...rest,
      runPodSizeClasses: classes,
      defaults,
      limits: { maxBodyBytes: 1 },
    });
  }
  if (pathname === "/v1/models")
    return cbor({ models: [{ name: "gateway", usedBy: [], representation: {} }] });
  if (pathname === "/v1/secret-keys") {
    return cbor({ offerLabel: "x", keys: [{ externalSecret: "g", ...KEY }] });
  }
  if (pathname === "/v1/agents") return cbor({ agents: [agent()] });
  if (request.method === "PUT") {
    const body = decode(new Uint8Array(await request.arrayBuffer())) as Form;
    sent.push({ headers: request.headers, body });
    if (refusal) return cbor(refusal, refusal.status as number);
    const match = request.headers.get("If-Match");
    if (match !== null && match !== `"${version}"`) {
      return cbor({ type: "urn:vymalo:agents:problem:stale", status: 412 }, 412);
    }
    form = body;
  }
  return cbor(agent());
}

beforeEach(() => {
  permissions = [READ, WRITE, PICK];
  form = CODER();
  kind = "coder";
  version = 1;
  classes = ["standard"];
  defaults = { maxAccessTier: "bypass" };
  asked = [];
  sent = [];
  refusal = null;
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
  return render(
    <AdminArea>
      <AgentDetail />
    </AdminArea>,
  );
};
const box = (name: string | RegExp) => screen.getByRole("textbox", { name }) as HTMLInputElement;
const type = (name: string, value: string) => fireEvent.change(box(name), { target: { value } });
const press = (name: string | RegExp) => fireEvent.click(screen.getByRole("button", { name }));
const choose = (name: string, value: string) =>
  fireEvent.change(screen.getByRole("combobox", { name }), { target: { value } });
const save = async () => {
  press("Save");
  await waitFor(() => expect(sent).toHaveLength(1));
};
const edit = async () => {
  const view = open("name=builder&edit");
  await screen.findByRole("button", { name: "Save" });
  return view;
};
const drawn = () =>
  document.body.innerHTML +
  [...document.querySelectorAll("input, textarea, select")]
    .map((i) => (i as HTMLInputElement).value)
    .join(" ");

describe("who may change a coder", () => {
  it("draws no Edit and no form without platform:agents.write", async () => {
    permissions = [READ, PICK];
    open("name=builder&edit");
    await screen.findByRole("heading", { name: "Builder" });
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.queryByRole("link", { name: "Edit" })).toBeNull();
  });

  it("offers Edit and New coder with it", async () => {
    open("name=builder");
    expect(await screen.findByRole("link", { name: "Edit" })).toBeTruthy();
    cleanup();
    resetPlatformMe();
    render(
      <AdminArea>
        <AgentsList />
      </AdminArea>,
    );
    expect(await screen.findByRole("link", { name: "New coder" })).toBeTruthy();
  });

  it("offers no Edit for a kind this page does not know", async () => {
    kind = "something-new";
    form = { name: "builder", title: "Builder", agent: { kind: "something-new" } };
    open("name=builder&edit");
    await screen.findByRole("heading", { name: "Builder" });
    expect(screen.queryByRole("button", { name: "Save" })).toBeNull();
    expect(screen.queryByRole("link", { name: "Edit" })).toBeNull();
  });

  it("without platform:secrets.pick shows the form, names what is missing and cannot save", async () => {
    permissions = [READ, WRITE];
    await edit();
    expect(box("Title").value).toBe("Builder");
    expect(screen.getAllByText(/platform:secrets\.pick/).length).toBeGreaterThan(0);
    expect(screen.getByText("Secret github-app, key private-key")).toBeTruthy();
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Save" }).hasAttribute("disabled")).toBe(true),
    );
    expect(asked).not.toContain("/v1/secret-keys");
  });
});

describe("saving a coder", () => {
  it("sends back what the page does not draw, and names it", async () => {
    await edit();
    expect(screen.getByText(/not shown here:/).textContent).toContain("model.extraBody.nested");
    expect(screen.getByText(/not shown here:/).textContent).toContain("somethingNew.kept");
    type("Title", "Better");
    await save();
    expect(sent[0]?.headers.get("If-Match")).toBe('"1"');
    const { description, image, agent: a, ...rest } = CODER();
    const { workers, opencodeModel, ...coder } = a;
    expect(sent[0]?.body).toStrictEqual({ ...rest, title: "Better", agent: coder });
  });

  it("changes the nested members it draws", async () => {
    await edit();
    type("Owners", "vymalo\n\n other ");
    type("Model alias", "b-model");
    choose("Highest access a person may pick", "bypass");
    choose("Pull requests as drafts", "false");
    choose("Run pods", "standard");
    await save();
    const body = sent[0]?.body as ReturnType<typeof CODER> & { agent: Form };
    expect(body.agent.github).toStrictEqual({
      appId: "Iv1.abc",
      privateKey: KEY,
      owners: ["vymalo", "other"],
    });
    expect(body.model).toStrictEqual({
      endpoint: "gateway",
      model: "b-model",
      extraBody: { nested: [1, "x"] },
    });
    expect(body.agent.maxAccessTier).toBe("bypass");
    expect(body.agent.prDraft).toBe(false);
    expect(body.agent.runPodSizeClass).toBe("standard");
  });

  it("turns push off with its last webhook", async () => {
    form = { ...CODER(), a2aPush: { allowedUrls: ["https://hooks.example.com/"] } };
    await edit();
    type("Webhooks a client may name", "");
    await save();
    expect("a2aPush" in (sent[0]?.body ?? {})).toBe(false);
  });

  it("puts each refused field's message at its box", async () => {
    await edit();
    refusal = {
      type: "urn:vymalo:agents:problem:validation",
      status: 422,
      errors: [
        { field: "agent.github.owners[0]", message: "is not a GitHub login" },
        { field: "model.model", message: "name a model alias" },
      ],
    };
    type("Title", "x");
    press("Save");
    await screen.findByText(/is not a GitHub login/);
    expect(box("Owners").getAttribute("aria-invalid")).toBe("true");
    expect(box("Model alias").getAttribute("aria-invalid")).toBe("true");
  });

  it("saves with one press when only the status moved since the form was opened", async () => {
    await edit();
    type("Title", "Better");
    version = 2;
    press("Save");
    await waitFor(() => expect(address.went).toEqual(["/admin/agent?name=builder"]));
    expect(sent.map((one) => one.headers.get("If-Match"))).toEqual(['"1"', '"2"']);
    expect(sent[1]?.body).toStrictEqual(sent[0]?.body);
  });

  it("says only the status changed after three tries, and saves again only when asked", async () => {
    await edit();
    // every write meets a newer tag
    refusal = { type: "urn:vymalo:agents:problem:stale", status: 412 };
    type("Title", "Better");
    press("Save");
    const load = await screen.findByRole("button", { name: /Load the new version/ });
    version = 2;
    fireEvent.click(load);
    await screen.findByText(STATUS_ONLY_LINE);
    expect(sent).toHaveLength(3);
    expect(box("Title").value).toBe("Better");
    refusal = null;
    press("Save");
    await waitFor(() => expect(sent).toHaveLength(4));
    expect(sent[3]?.headers.get("If-Match")).toBe('"2"');
  });
});

describe("what could be a credential", () => {
  const HOOK = "https://bot:s3cret@hooks.example.com/a2a";

  it("is never on the screen, and is sent back as read", async () => {
    form = {
      ...CODER(),
      image: "bot:s3cret@registry.example/coder:1",
      a2aPush: { allowedUrls: [HOOK] },
      a2aCardSigning: { key: KEY, jku: "https://bot:s3cret@keys.example.com/jwks" },
    };
    await edit();
    expect(drawn()).not.toContain("s3cret");
    expect(screen.getByText(/not shown here:/).textContent).toContain("a2aPush.allowedUrls");
    type("Title", "Better");
    await save();
    expect(sent[0]?.body.a2aPush).toStrictEqual({ allowedUrls: [HOOK] });
    expect(sent[0]?.body.image).toBe("bot:s3cret@registry.example/coder:1");
    expect(sent[0]?.body.a2aCardSigning).toStrictEqual(form.a2aCardSigning);
  });
});

describe("what the person types is never taken from them", () => {
  const HOOK = "https://bot:s3cret@hooks.example.com/a2a";
  const HOOKS = "Webhooks a client may name";

  it("keeps the webhooks box while an address with a user name is typed", async () => {
    await edit();
    for (const typed of ["bot@hooks", "hooks.example.com?k", "hooks.example.com#x", HOOK]) {
      type(HOOKS, typed);
      expect(box(HOOKS).value).toBe(typed);
    }
    await save();
    expect(sent[0]?.body.a2aPush).toStrictEqual({ allowedUrls: [HOOK] });
  });

  it("asks when a hidden list arrives where one was typed, and draws nothing of it", async () => {
    await edit();
    type(HOOKS, "mine.example.com");
    // somebody else saves before this person does
    form = { ...CODER(), a2aPush: { allowedUrls: [HOOK] } };
    version = 2;
    await save();
    fireEvent.click(await screen.findByRole("button", { name: /Load the new version/ }));
    const theirs = await screen.findByRole("radio", {
      name: "Take theirs: A list that is not shown here",
    });
    expect(screen.getByRole("radio", { name: "Keep mine: mine.example.com" })).toBeTruthy();
    expect(drawn()).not.toContain("s3cret");
    expect(screen.getByRole("button", { name: "Save" }).hasAttribute("disabled")).toBe(true);
    fireEvent.click(theirs);
    expect(screen.queryByRole("textbox", { name: HOOKS })).toBeNull();
    expect(screen.getByText(/you both changed it/).textContent).toContain(HOOKS);
    expect(drawn()).not.toContain("s3cret");
    press("Save");
    await waitFor(() => expect(sent).toHaveLength(2));
    expect(sent[1]?.body.a2aPush).toStrictEqual({ allowedUrls: [HOOK] });
  });

  it("sends no image when a hidden one is replaced by nothing", async () => {
    form = { ...CODER(), image: "bot:s3cret@registry.example/coder:1" };
    await edit();
    press("Replace the image");
    await save();
    expect("image" in (sent[0]?.body ?? {})).toBe(false);
  });
});

describe("what gives an agent more reach", () => {
  it("says so beside each box", async () => {
    await edit();
    const said = document.body.textContent ?? "";
    for (const words of [
      /act on their repositories that the App is installed on/i,
      /holds it, and with it what the App may do/i,
      /empty: it cannot create repositories/i,
      /bypass also renames and deletes them, with no consent form/i,
      /they run next to the App's private key/i,
      /receives the agent's prompts/i,
      /sends it its calls/i,
      /every tool server of this agent may use plain http/i,
      /administrators only/i,
      /holds the App's private key/i,
      /sends task notifications there/i,
      /read and never write/i,
    ]) {
      expect(said).toMatch(words);
    }
  });

  it("offers no access level above the deployment's, and no image when none may be pinned", async () => {
    defaults = { maxAccessTier: "edits", allowedImageRegistries: [] };
    await edit();
    const tier = screen.getByRole("combobox", { name: "Highest access a person may pick" });
    expect([...tier.querySelectorAll("option")].map((o) => o.value)).toStrictEqual([
      "",
      "plan",
      "edits",
    ]);
    expect(screen.queryByRole("textbox", { name: "Image" })).toBeNull();
  });

  it("draws no box the platform refuses beside a shared object", async () => {
    form = { ...CODER(), environment: "large", toolUniverse: "coding", policy: "devs" };
    delete (form as Form).toolServers;
    delete (form as Form).audience;
    await edit();
    for (const name of ["Image", "Tool servers", "Who may use it"]) {
      expect(screen.queryByRole("textbox", { name })).toBeNull();
    }
    expect(screen.queryByRole("checkbox", { name: /plain http/ })).toBeNull();
    // the three names are in boxes of their own now, not among the members that are not shown
    expect(screen.getByText(/not shown here:/).textContent).not.toContain("environment");
    expect(document.body.textContent).toContain("large");
  });
});

describe("who may use a coder", () => {
  it("says beside the form that more people get in, also with a line still being typed", async () => {
    await edit();
    expect(screen.queryByText(/This lets more people in/)).toBeNull();
    type("Who may use it", "agent.use:builder\nsupport\n");
    expect(screen.getByText(/This lets more people in/).textContent).toContain("role support.");
    type("Who may use it", "");
    expect(screen.queryByText(/This lets more people in/)).toBeNull();
  });
});

describe("a new coder", () => {
  it("is created only if the name is free, with what was filled in", async () => {
    open("new");
    await screen.findByRole("combobox", { name: "Model endpoint" });
    type("Name", "fixer");
    type("Title", "Fixer");
    await screen.findByRole("option", { name: "gateway" });
    choose("Model endpoint", "gateway");
    type("Model alias", "a-model");
    type("GitHub App client ID", "Iv1.x");
    await screen.findAllByRole("option", { name: /github-app/ });
    choose("GitHub App private key", JSON.stringify(KEY));
    type("Owners", "vymalo");
    await save();
    expect(sent[0]?.headers.get("If-None-Match")).toBe("*");
    expect(sent[0]?.body).toStrictEqual({
      name: "fixer",
      title: "Fixer",
      model: { endpoint: "gateway", model: "a-model" },
      agent: { kind: "coder", github: { appId: "Iv1.x", privateKey: KEY, owners: ["vymalo"] } },
    });
    await waitFor(() => expect(address.went).toContain("/admin/agent?name=fixer"));
  });
});
