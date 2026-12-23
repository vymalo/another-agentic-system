// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { decode, encode } from "cborg";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPlatformMe } from "@/lib/platform/access";
import { setRuntimeConfig } from "@/lib/runtime-config";
import { AdminArea } from "../components/admin-area";
import { AgentDetail } from "../components/agent-detail";

const address = vi.hoisted(() => ({ query: "" }));
vi.mock("next/navigation", () => ({
  useSearchParams: () => new URLSearchParams(address.query),
  useRouter: () => ({ replace: () => {} }),
}));

type Form = Record<string, unknown>;

const KEY = { secret: "github-app", key: "private-key" };
const CODER = (more: Form = {}): Form => ({
  name: "builder",
  title: "Builder",
  toolServers: ["search"],
  allowInsecureHttp: false,
  audience: ["agent.use:builder"],
  model: { endpoint: "gateway", model: "a-model" },
  agent: { kind: "coder", github: { appId: "Iv1.abc", privateKey: KEY, owners: ["vymalo"] } },
  ...more,
});
/** A coder that leaves what a shared object stands for empty. */
const BARE = (more: Form = {}) => {
  const { audience, ...rest } = CODER({ toolServers: [], ...more });
  return rest;
};
const shared = (name: string, form: Form) => ({
  name,
  title: null,
  usedBy: [],
  representation: { form },
});
const OBJECTS = () => ({
  environments: [
    shared("large", {
      image: { ref: "registry.example/agent:1" },
      audienceTokens: [{ name: "api", audience: "tickets" }],
    }),
    shared("small", {}),
  ],
  securityProfiles: [shared("strict", { images: { requireDigest: true } }), shared("loose", {})],
  toolUniverses: [
    shared("base", { mcpServers: { web: { provider: "web" } }, githubMcp: { sidecar: true } }),
    shared("coding", {
      extends: ["base"],
      mcpServers: { search: { provider: "search" } },
      allowInsecureHttp: true,
    }),
    shared("narrow", { mcpServers: { search: { provider: "search", include: ["find"] } } }),
  ],
  policies: [
    shared("devs", { audience: ["agent.use:builder"] }),
    shared("all", { audience: ["*"] }),
  ],
});

let permissions: string[] = [];
let form: Form = {};
let objects: ReturnType<typeof OBJECTS>;
let failing = "";
let deploymentGithub: unknown = null;
let sent: Form[] = [];

const cbor = (value: unknown, status = 200) =>
  new Response(new Uint8Array(encode(value)), {
    status,
    headers: { "Content-Type": "application/cbor", ETag: '"1"' },
  });
const MEMBERS: Record<string, keyof ReturnType<typeof OBJECTS>> = {
  "/v1/environments": "environments",
  "/v1/security-profiles": "securityProfiles",
  "/v1/tool-universes": "toolUniverses",
  "/v1/policies": "policies",
};

async function answer(request: Request): Promise<Response> {
  const { pathname } = new URL(request.url);
  if (pathname === "/v1/me") return cbor({ permissions });
  if (pathname === "/v1/info") {
    const rest = { version: "1", namespace: "a", offerLabel: "x", reasoningEfforts: [] };
    const defaults = { maxAccessTier: "bypass", coder: { githubMcp: deploymentGithub } };
    return cbor({ ...rest, runPodSizeClasses: [], defaults, limits: { maxBodyBytes: 1 } });
  }
  if (pathname === "/v1/models") {
    return cbor({ models: [{ name: "gateway", usedBy: [], representation: {} }] });
  }
  if (pathname === "/v1/secret-keys") return cbor({ offerLabel: "x", keys: [] });
  const member = MEMBERS[pathname];
  if (member) {
    if (failing === pathname) {
      return cbor({ type: "urn:vymalo:agents:problem:unavailable" }, 503);
    }
    return cbor({ [member]: objects[member] });
  }
  if (request.method === "PUT") {
    form = decode(new Uint8Array(await request.arrayBuffer())) as Form;
    sent.push(form);
  }
  return cbor({
    name: "builder",
    title: "Builder",
    kind: (form.agent as Form).kind,
    state: "ready",
    suspend: false,
    deleting: false,
    managedBy: "dashboard",
    tags: [],
    audience: null,
    conditions: [],
    representation: { form: { deployment: {}, form } },
  });
}

beforeEach(() => {
  permissions = ["platform:agents.read", "platform:agents.write", "platform:secrets.pick"];
  form = CODER();
  objects = OBJECTS();
  failing = "";
  deploymentGithub = null;
  sent = [];
  setRuntimeConfig({ platformApiUrl: "https://app.test" });
  resetPlatformMe();
  vi.stubGlobal("fetch", answer);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const PICKS = ["Environment", "Security profile", "Tool universe", "Policy"];
const pick = (name: string) => screen.getByRole("combobox", { name }) as HTMLSelectElement;
const choose = (name: string, value: string) => fireEvent.change(pick(name), { target: { value } });
const type = (name: string, value: string) =>
  fireEvent.change(screen.getByRole("textbox", { name }), { target: { value } });
const saveButton = () => screen.getByRole("button", { name: "Save" });
const save = async () => {
  fireEvent.click(saveButton());
  await waitFor(() => expect(sent).toHaveLength(1));
};
const edit = async () => {
  address.query = "name=builder&edit";
  render(
    <AdminArea>
      <AgentDetail />
    </AdminArea>,
  );
  await screen.findByRole("button", { name: "Save" });
  await screen.findByRole("option", { name: "gateway" });
};
const loaded = async () => {
  await edit();
  await screen.findByRole("option", { name: "large" });
  await screen.findByRole("option", { name: "coding" });
  await screen.findByRole("option", { name: "all" });
  await screen.findByRole("option", { name: "strict" });
};
const said = () => document.body.textContent ?? "";

describe("the four pickers", () => {
  it("offer none and each object, and say what none means", async () => {
    await loaded();
    for (const name of PICKS) {
      expect(pick(name).value).toBe("");
      expect(pick(name).options[0]?.textContent).toBe("None");
    }
    expect([...pick("Tool universe").options].map((o) => o.value)).toEqual([
      "",
      "base",
      "coding",
      "narrow",
    ]);
    expect(said()).toContain("None: the deployment's security settings.");
    expect(said()).toContain("with none, administrators only");
  });

  it("send the chosen name, and nothing for none", async () => {
    form = BARE({ securityProfile: "strict" });
    await loaded();
    choose("Environment", "small");
    choose("Security profile", "");
    choose("Policy", "devs");
    await save();
    expect(sent[0]?.environment).toBe("small");
    expect(sent[0]?.policy).toBe("devs");
    expect("securityProfile" in (sent[0] ?? {})).toBe(false);
    expect("audience" in (sent[0] ?? {})).toBe(false);
  });

  it("keep a name the list lacks, say so and save it unchanged", async () => {
    form = BARE({ environment: "gone", policy: "hidden" });
    await loaded();
    expect(pick("Environment").value).toBe("gone");
    expect(said()).toContain("gone is not in the list");
    type("Title", "Better");
    await save();
    expect(sent[0]).toMatchObject({ environment: "gone", policy: "hidden" });
  });

  it("show and keep a value whose list failed, with a retry", async () => {
    form = BARE({ toolUniverse: "coding" });
    failing = "/v1/tool-universes";
    await edit();
    await screen.findByText(/The list could not be read/);
    expect(screen.queryByRole("combobox", { name: "Tool universe" })).toBeNull();
    expect(said()).toContain("coding");
    type("Title", "Better");
    await save();
    expect(sent[0]?.toolUniverse).toBe("coding");
  });

  it("read the list again on retry", async () => {
    failing = "/v1/policies";
    await edit();
    const retry = await screen.findByRole("button", { name: /Retry/ });
    failing = "";
    fireEvent.click(retry);
    expect(await screen.findByRole("option", { name: "all" })).toBeTruthy();
  });

  it("keep a value that is not a name as it is", async () => {
    form = BARE({ environment: { image: "x" } });
    await edit();
    expect(screen.queryByRole("combobox", { name: "Environment" })).toBeNull();
    expect(said()).toContain("Set inline");
    type("Title", "Better");
    await save();
    expect(sent[0]?.environment).toEqual({ image: "x" });
  });
});

describe("what the platform refuses together", () => {
  it.each([
    ["Policy", "devs", "Who may use it", /A policy says who may use it/],
    ["Tool universe", "coding", "Tool servers", /A tool universe brings the tools/],
    ["Environment", "large", "Image", /An environment brings the image/],
  ])("says so before saving: %s", async (name, value, box, line) => {
    form = CODER({ image: "registry.example/mine:1" });
    await loaded();
    choose(name, value);
    expect(screen.getByText(line)).toBeTruthy();
    expect(saveButton().hasAttribute("disabled")).toBe(true);
    // the other field is still there, as it was
    expect((screen.getByRole("textbox", { name: box }) as HTMLInputElement).value).not.toBe("");
    type(box, "");
    expect(screen.queryByText(line)).toBeNull();
    await waitFor(() => expect(saveButton().hasAttribute("disabled")).toBe(false));
    expect(pick(name).value).toBe(value);
  });
});

describe("what gives the agent more reach", () => {
  const more = () => said().match(/This lets more people in[^.]*\./)?.[0];

  it("says a policy that lets more people in, and not one that does not", async () => {
    form = BARE({ policy: "devs" });
    await loaded();
    expect(more()).toBeUndefined();
    choose("Policy", "all");
    expect(more()).toContain("everyone");
  });

  it("compares a policy with the agent's own audience", async () => {
    await loaded();
    type("Who may use it", "");
    choose("Policy", "devs");
    expect(more()).toBeUndefined();
    choose("Policy", "all");
    expect(more()).toContain("everyone");
  });

  it("says nothing of more people when who may use it now is not known", async () => {
    form = BARE({ policy: "hidden" });
    await loaded();
    choose("Policy", "all");
    expect(more()).toBeUndefined();
  });

  it("says when a digest is no longer required", async () => {
    form = BARE({ securityProfile: "strict" });
    await loaded();
    const line = /no longer has to be pinned to a digest/;
    expect(said()).not.toMatch(line);
    choose("Security profile", "loose");
    expect(said()).toMatch(line);
    choose("Security profile", "");
    expect(said()).toMatch(line);
    choose("Security profile", "strict");
    expect(said()).not.toMatch(line);
  });

  it("says what a tool universe adds, with what it builds on", async () => {
    form = BARE();
    await loaded();
    choose("Tool universe", "coding");
    expect(said()).toContain(
      "Adds: tool servers web, search; the GitHub tools; plain http:// servers.",
    );
  });

  it("says when a universe's narrowed server is opened up", async () => {
    form = BARE({ toolUniverse: "narrow" });
    await loaded();
    expect(said()).not.toContain("Adds:");
    type("Title", "Better");
    choose("Tool universe", "");
    expect(said()).not.toContain("Adds:");
    choose("Tool universe", "coding");
    expect(said()).toContain("tool servers web, search");
  });

  it("says an environment's own image and tokens", async () => {
    form = BARE();
    await loaded();
    choose("Environment", "large");
    expect(said()).toContain("Runs the image registry.example/agent:1");
    expect(said()).toContain("Gets service account tokens for: tickets.");
    choose("Environment", "small");
    expect(said()).not.toContain("Runs the image");
  });
});

const FOLDER = (more: Form = {}): Form => ({
  name: "builder",
  title: "Builder",
  model: { endpoint: "gateway", model: "a-model" },
  agent: { kind: "folder", files: { "instructions.md": "Be brief." } },
  ...more,
});
const A2A = (more: Form = {}): Form => ({
  name: "builder",
  title: "Builder",
  agent: { kind: "a2a", image: "registry.example/mine:1" },
  ...more,
});
/** The form of another kind, its lists read. */
const open = async () => {
  address.query = "name=builder&edit";
  render(
    <AdminArea>
      <AgentDetail />
    </AdminArea>,
  );
  await screen.findByRole("option", { name: "large" });
  await screen.findByRole("option", { name: "all" });
  await screen.findByRole("option", { name: "strict" });
};
const boxes = () => PICKS.filter((name) => screen.queryByRole("combobox", { name }));
const hint = (name: string) => pick(name).parentElement?.textContent ?? "";

describe.each([
  ["folder", FOLDER, PICKS],
  ["a2a", A2A, ["Environment", "Security profile", "Policy"]],
])("the pickers of a %s agent", (_kind, FORM, expected) => {
  it("are the ones the platform takes", async () => {
    form = FORM();
    await open();
    expect(boxes()).toEqual(expected);
  });

  it("send the chosen name, and nothing for none", async () => {
    form = FORM({ securityProfile: "strict" });
    await open();
    choose("Environment", "small");
    choose("Security profile", "");
    choose("Policy", "devs");
    await save();
    expect(sent[0]).toMatchObject({ environment: "small", policy: "devs" });
    expect("securityProfile" in (sent[0] ?? {})).toBe(false);
    expect("audience" in (sent[0] ?? {})).toBe(false);
  });

  it("say before saving that a policy and roles of its own are refused together", async () => {
    form = FORM({ audience: ["agent.use:builder"] });
    await open();
    choose("Policy", "devs");
    expect(screen.getByText(/A policy says who may use it/)).toBeTruthy();
    expect(saveButton().hasAttribute("disabled")).toBe(true);
    type("Who may use it", "");
    await save();
    expect(sent[0]?.policy).toBe("devs");
  });

  it("say what gives more reach", async () => {
    form = FORM({ securityProfile: "strict" });
    await open();
    choose("Policy", "all");
    choose("Security profile", "");
    expect(said()).toContain("This lets more people in");
    expect(said()).toContain("no longer has to be pinned to a digest");
  });

  it("keep a value whose list could not be read", async () => {
    form = FORM({ policy: "devs" });
    failing = "/v1/policies";
    address.query = "name=builder&edit";
    render(
      <AdminArea>
        <AgentDetail />
      </AdminArea>,
    );
    await screen.findByText(/The list could not be read/);
    type("Title", "Better");
    await save();
    expect(sent[0]?.policy).toBe("devs");
  });
});

describe("what only one kind has", () => {
  const github = /GitHub tools/;

  it("claims the deployment's GitHub tools for a coder only", async () => {
    deploymentGithub = { image: "x" };
    await loaded();
    expect(hint("Tool universe")).toMatch(github);
    cleanup();
    resetPlatformMe();
    form = FOLDER({ toolUniverse: "narrow" });
    await open();
    choose("Tool universe", "");
    expect(said()).not.toMatch(github);
  });

  it("refuses a folder agent's universe beside its own tool servers", async () => {
    form = FOLDER({ toolServers: ["search"] });
    await open();
    choose("Tool universe", "coding");
    expect(screen.getByText(/A tool universe brings the tools/)).toBeTruthy();
    expect(saveButton().hasAttribute("disabled")).toBe(true);
  });

  it("says a folder agent's new image, and refuses it beside an image of its own", async () => {
    form = FOLDER({ image: "registry.example/mine:1" });
    await open();
    choose("Environment", "large");
    expect(said()).toContain("Runs the image registry.example/agent:1");
    expect(screen.getByText(/An environment brings the image/)).toBeTruthy();
    expect(saveButton().hasAttribute("disabled")).toBe(true);
  });

  it.each([
    ["an image", { image: { ref: "a/b:1" } }],
    ["a cache", { cache: { existingClaim: "c" } }],
    ["volumes", { volumes: [{ name: "work" }] }],
    ["service account tokens", { audienceTokens: [{ name: "api", audience: "tickets" }] }],
  ])("refuses an A2A image an environment with %s", async (_what, held) => {
    objects.environments.push(shared("heavy", held));
    form = A2A();
    await open();
    const line = /which an A2A image cannot take/;
    choose("Environment", "heavy");
    expect(screen.getByText(line)).toBeTruthy();
    expect(saveButton().hasAttribute("disabled")).toBe(true);
    choose("Environment", "small");
    expect(screen.queryByText(line)).toBeNull();
    expect(saveButton().hasAttribute("disabled")).toBe(false);
  });

  it.each(["", "small"])(
    "opens an A2A agent that names an environment with tokens, says why, and saves once %j is chosen",
    async (next) => {
      objects.environments.push(
        shared("tokens", { audienceTokens: [{ name: "api", audience: "tickets" }] }),
      );
      form = A2A({ environment: "tokens" });
      await open();
      expect(pick("Environment").value).toBe("tokens");
      expect(
        screen.getByText(/service account tokens, which an A2A image cannot take/),
      ).toBeTruthy();
      expect(saveButton().hasAttribute("disabled")).toBe(true);
      choose("Environment", next);
      await save();
      expect(sent[0]?.environment).toBe(next || undefined);
    },
  );

  it("speaks of no model or tools to an A2A image", async () => {
    form = A2A();
    await open();
    for (const name of ["Environment", "Security profile", "Policy"]) {
      expect(hint(name)).not.toMatch(/model|tool/i);
    }
  });
});
