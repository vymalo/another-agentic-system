// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { decode, encode } from "cborg";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPlatformMe } from "@/lib/platform/access";
import { setRuntimeConfig } from "@/lib/runtime-config";
import { AdminArea } from "../components/admin-area";
import { AgentDetail } from "../components/agent-detail";
import { AgentsList } from "../components/agents-list";
import { SharedSection } from "../components/shared-section";
import { AccessSection } from "./access-section";

const address = vi.hoisted(() => ({ query: "", went: [] as string[] }));
vi.mock("next/navigation", () => ({
  useSearchParams: () => new URLSearchParams(address.query),
  useRouter: () => ({ replace: (href: string) => address.went.push(href) }),
}));

const READ = "platform:agents.read";
const WRITE = "platform:agents.write";
const CLOUD = "k-0123456789abcdef01234567-a1b2c3";

let permissions: string[] = [];
let audiences: Record<string, string[] | null> = {};
let form: Record<string, unknown> = {};
let managedBy = "dashboard";
let yamlOnly = false;
let version = 1;
let sent: { body: Record<string, unknown>; match: string | null }[] = [];
let refusal: Record<string, unknown> | null = null;
let asked: string[] = [];
let policiesFail = false;

const cbor = (value: unknown, status = 200) =>
  new Response(new Uint8Array(encode(value)), {
    status,
    headers: { "Content-Type": "application/cbor", ETag: `"${version}"` },
  });

const summary = (name: string) => ({
  name,
  title: null,
  description: null,
  kind: "folder",
  state: "ready",
  suspend: false,
  deleting: false,
  managedBy: name === "managed" ? "gitops" : "dashboard",
  audience: audiences[name],
  tags: [],
  conditions: [],
  configDigest: null,
});

const policy = (name: string, values: string[] | null, usedBy: string[]) => ({
  name,
  title: null,
  managedBy: "dashboard",
  deleting: false,
  usedBy,
  usedByCount: usedBy.length,
  representation: values
    ? { form: { name, title: name, audience: values } }
    : { yamlOnly: [{ object: "AccessPolicy", path: "spec.rules", reason: "no form says it" }] },
});

async function answer(request: Request): Promise<Response> {
  const { pathname } = new URL(request.url);
  asked.push(`${request.method} ${pathname}`);
  if (pathname === "/v1/me") return cbor({ permissions });
  if (pathname === "/v1/agents") return cbor({ agents: Object.keys(audiences).map(summary) });
  if (pathname === "/v1/policies") {
    if (policiesFail) return cbor({ type: "urn:vymalo:agents:problem:unavailable" }, 503);
    return cbor({
      policies: [
        policy("team", ["developers", "ops"], ["by-policy"]),
        policy("opaque", null, ["by-yaml-policy"]),
      ],
    });
  }
  if (request.method === "PUT") {
    sent.push({
      body: decode(new Uint8Array(await request.arrayBuffer())),
      match: request.headers.get("If-Match"),
    });
    if (refusal) return cbor(refusal, refusal.status as number);
    if (sent.at(-1)?.match !== `"${version}"`) {
      return cbor({ type: "urn:vymalo:agents:problem:stale", status: 412 }, 412);
    }
    form = sent.at(-1)?.body ?? form;
    version += 1;
  }
  if (pathname === "/v1/policies/team") return cbor(policy("team", ["developers"], ["by-policy"]));
  const name = pathname.split("/").at(-1) as string;
  return cbor({
    ...summary(name),
    managedBy,
    status: null,
    configStatus: null,
    representation: yamlOnly
      ? {
          yamlOnly: [{ object: "AgentService", path: "spec.placement", reason: "no form says it" }],
        }
      : { form: { deployment: {}, form } },
  });
}

beforeEach(() => {
  permissions = [READ, WRITE];
  audiences = {
    builder: ["developers"],
    chat: ["*"],
    fresh: null,
    managed: [],
    "by-policy": null,
    "by-yaml-policy": null,
    [CLOUD]: ["*"],
  };
  form = {
    name: "builder",
    title: "Builder",
    tags: ["code"],
    agent: { kind: "folder", files: {} },
    audience: ["developers"],
  };
  managedBy = "dashboard";
  yamlOnly = false;
  version = 1;
  sent = [];
  refusal = null;
  asked = [];
  policiesFail = false;
  address.went = [];
  setRuntimeConfig({ platformApiUrl: "https://app.test" });
  resetPlatformMe();
  vi.stubGlobal("fetch", answer);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const open = (query = "") => {
  address.query = query;
  return render(
    <AdminArea section="access">
      <AccessSection />
    </AdminArea>,
  );
};
const row = async (name: string) =>
  (await screen.findByRole("rowheader", { name: new RegExp(`^${name}`) })).closest(
    "tr",
  ) as HTMLElement;
const radio = (name: string) => screen.getByRole("radio", { name }) as HTMLInputElement;
const roles = () => screen.getByRole("textbox", { name: "Roles" }) as HTMLTextAreaElement;
const type = (value: string) => fireEvent.change(roles(), { target: { value } });
const saveButton = () => screen.getByRole("button", { name: "Save" }) as HTMLButtonElement;
const save = async () => {
  fireEvent.click(saveButton());
  await waitFor(() => expect(sent.length).toBeGreaterThan(0));
};
const edit = async () => {
  open("agent=builder");
  await screen.findByRole("group", { name: "Who may use it" });
};

describe("the access table", () => {
  it("says who may use each agent, as the chat reads it", async () => {
    open();
    expect(await screen.findByRole("columnheader", { name: "Agent" })).toBeTruthy();
    expect(screen.getByRole("columnheader", { name: "Who may use it" })).toBeTruthy();
    for (const [name, words] of [
      ["builder", "developers"],
      ["chat", "Everyone who may use agents"],
      ["fresh", "Administrators only"],
      ["managed", "Administrators only"],
      ["by-policy", "developers, ops"],
      ["by-yaml-policy", "Not known"],
      // its own audience says everyone, and the chat ignores it
      [CLOUD, "Only the person it belongs to"],
    ] as const) {
      expect((await row(name)).textContent, name).toContain(words);
    }
    const policyLink = within(await row("by-policy")).getByRole("link", { name: "Policy team" });
    expect(policyLink.getAttribute("href")).toBe("/admin/policies?name=team");
  });

  it("offers a change only to who may make it, and only where there is one to make", async () => {
    open();
    expect(await screen.findByRole("link", { name: "Change who may use builder" })).toBeTruthy();
    for (const name of ["managed", "by-policy", CLOUD]) {
      expect(screen.queryByRole("link", { name: `Change who may use ${name}` }), name).toBeNull();
    }
    cleanup();
    permissions = [READ];
    resetPlatformMe();
    open();
    await row("builder");
    expect(screen.queryByRole("link", { name: /^Change/ })).toBeNull();
  });

  it("is not offered to a person who may not read agents, and nothing is read", async () => {
    permissions = [];
    open();
    expect(await screen.findByText(/You do not have access/)).toBeTruthy();
    expect(screen.queryByRole("table")).toBeNull();
    expect(screen.queryByRole("link", { name: "Access" })).toBeNull();
    expect(asked).toEqual(["GET /v1/me"]);
  });
});

describe("changing who may use one agent", () => {
  it("sends the whole form on the version read, and says first that more people get in", async () => {
    await edit();
    expect(radio("People with these roles").checked).toBe(true);
    expect(saveButton().disabled).toBe(true);
    type("developers\nsupport\n");
    expect(screen.getByText(/This lets more people in/).textContent).toContain("support");
    await save();
    expect(sent[0]?.match).toBe('"1"');
    expect(sent[0]?.body).toEqual({ ...form, audience: ["developers", "support"] });
    expect(await screen.findByText("Saved.")).toBeTruthy();
    expect(screen.queryByText(/This lets more people in/)).toBeNull();
  });

  it("says nothing of more people when fewer get in, and sends no audience for administrators only", async () => {
    await edit();
    fireEvent.click(radio("Administrators only"));
    expect(screen.queryByText(/This lets more people in/)).toBeNull();
    await save();
    expect(sent[0]?.body).not.toHaveProperty("audience");
  });

  it("names everyone as everyone who may use agents, and warns", async () => {
    await edit();
    fireEvent.click(radio("Everyone who may use agents"));
    expect(screen.getByText(/This lets more people in/)).toBeTruthy();
    await save();
    expect(sent[0]?.body.audience).toEqual(["*"]);
  });

  it("says that an empty list of roles is administrators only", async () => {
    await edit();
    type("");
    expect(screen.getByText("With no role, only administrators may use it.")).toBeTruthy();
  });

  it("saves with one press when only the status moved since the agent was read", async () => {
    await edit();
    type("developers\nsupport");
    version = 2;
    await save();
    expect(await screen.findByText("Saved.")).toBeTruthy();
    expect(sent.map((one) => one.match)).toEqual(['"1"', '"2"']);
    expect(sent[1]?.body).toEqual(sent[0]?.body);
  });

  it("writes nothing over another person's change, and shows both", async () => {
    await edit();
    type("developers\nsupport");
    form = { ...form, audience: ["ops"], title: "Builder 2" };
    version = 2;
    refusal = { type: "urn:vymalo:agents:problem:stale", status: 412, detail: "read it again" };
    await save();
    fireEvent.click(await screen.findByRole("button", { name: /Load the new version/ }));
    expect(await screen.findByRole("radio", { name: "Take theirs: ops" })).toBeTruthy();
    expect(screen.getByRole("radio", { name: "Keep mine: developers, support" })).toBeTruthy();
    expect(saveButton().disabled).toBe(true);
    expect(sent).toHaveLength(1);
    fireEvent.click(screen.getByRole("radio", { name: "Keep mine: developers, support" }));
    refusal = null;
    fireEvent.click(saveButton());
    await waitFor(() => expect(sent).toHaveLength(2));
    expect(sent[1]?.match).toBe('"2"');
    expect(sent[1]?.body).toMatchObject({
      title: "Builder 2",
      audience: ["developers", "support"],
    });
  });

  it("stops when the agent follows a policy now", async () => {
    await edit();
    type("developers\nsupport");
    const { audience: _, ...rest } = form;
    form = { ...rest, policy: "team" };
    version = 2;
    refusal = { type: "urn:vymalo:agents:problem:stale", status: 412, detail: "read it again" };
    await save();
    fireEvent.click(await screen.findByRole("button", { name: /Load the new version/ }));
    expect(await screen.findByText(/It can no longer be changed here/)).toBeTruthy();
    expect(saveButton().disabled).toBe(true);
  });

  it("names the permission a 403 lacks", async () => {
    await edit();
    type("support");
    refusal = {
      type: "urn:vymalo:agents:problem:forbidden",
      status: 403,
      detail: "no",
      permission: "platform:agents.write",
    };
    await save();
    expect((await screen.findByRole("alert")).textContent).toContain("platform:agents.write");
    expect(roles().value).toBe("support");
  });

  it("asks for the secret permission before an agent that names a Secret is saved", async () => {
    form = { ...form, agent: { kind: "folder", env: [{ secret: { secret: "a", key: "b" } }] } };
    await edit();
    type("support");
    expect(screen.getByText(/platform:secrets.pick/)).toBeTruthy();
    expect(saveButton().disabled).toBe(true);
  });

  it("has no form without the write permission", async () => {
    permissions = [READ];
    open("agent=builder");
    expect(await screen.findByText("platform:agents.write")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Save" })).toBeNull();
  });

  it.each([
    ["GitOps manages it", () => (managedBy = "gitops"), /GitOps manages this agent/],
    ["no form says it", () => (yamlOnly = true), /cannot be changed here/],
    ["a policy says it", () => (form = { name: "builder", policy: "team" }), /policy team/],
  ])("has no form when %s", async (_, arrange, words) => {
    arrange();
    open("agent=builder");
    expect(await screen.findByText(words)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Save" })).toBeNull();
  });

  it("has no form for a person's own cloud agent", async () => {
    open(`agent=${CLOUD}`);
    expect(await screen.findByText(/Only the person it belongs to/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Save" })).toBeNull();
  });
});

describe("changing a policy", () => {
  it("says first that more people get in, on every agent that names it", async () => {
    permissions = [READ, "platform:policies.write"];
    address.query = "name=team&edit";
    render(
      <AdminArea section="policies">
        <SharedSection slug="policies" />
      </AdminArea>,
    );
    const box = await screen.findByRole("textbox", { name: "Audience" });
    expect(screen.queryByText(/This lets more people in/)).toBeNull();
    fireEvent.change(box, { target: { value: "developers\nsupport\n" } });
    expect(screen.getByText(/This lets more people in/).textContent).toContain("role support.");
  });
});

describe("the agents list, where a policy decides", () => {
  const list = () =>
    render(
      <AdminArea>
        <AgentsList />
      </AdminArea>,
    );
  const card = async (name: string) =>
    (await screen.findByRole("heading", { name })).closest("li") as HTMLElement;

  it("says the policy's audience", async () => {
    list();
    expect((await card("by-policy")).textContent).toContain("developers, ops");
    expect((await card("by-policy")).textContent).not.toContain("Administrators only");
    expect((await card("fresh")).textContent).toContain("Administrators only");
    expect((await card(CLOUD)).textContent).toContain("Only the person it belongs to");
  });

  it("says it is not known when the policies cannot be read, never administrators only", async () => {
    policiesFail = true;
    list();
    expect((await card("by-policy")).textContent).toContain("Not known");
    expect((await card("fresh")).textContent).not.toContain("Administrators only");
    // an agent with an audience of its own names no policy
    expect((await card("builder")).textContent).toContain("developers");
  });
});

describe("an agent's page, where a policy decides", () => {
  const page = async (name: string) => {
    address.query = `name=${name}`;
    render(
      <AdminArea>
        <AgentDetail />
      </AdminArea>,
    );
    return (await screen.findByText("Audience")).nextElementSibling as HTMLElement;
  };

  it("says the policy's audience", async () => {
    expect((await page("by-policy")).textContent).toBe("developers, ops");
  });

  it("says it is not known when the policies cannot be read", async () => {
    policiesFail = true;
    expect((await page("by-policy")).textContent).toContain("Not known");
  });
});
