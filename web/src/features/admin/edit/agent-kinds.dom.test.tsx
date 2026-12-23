// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { decode, encode } from "cborg";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPlatformMe } from "@/lib/platform/access";
import { setRuntimeConfig } from "@/lib/runtime-config";
import { AdminArea } from "../components/admin-area";
import { AgentDetail } from "../components/agent-detail";
import { AgentsList } from "../components/agents-list";

const address = vi.hoisted(() => ({ query: "", went: [] as string[] }));
vi.mock("next/navigation", () => ({
  useSearchParams: () => new URLSearchParams(address.query),
  useRouter: () => ({ replace: (href: string) => address.went.push(href) }),
}));

const ALL = ["platform:agents.read", "platform:agents.write", "platform:secrets.pick"];
const NO_PICK = ["platform:agents.read", "platform:agents.write"];
const KEY = { secret: "tool", key: "token" };
const PLAIN = "s3cret-plain";

const FOLDER = () => ({
  name: "writer",
  title: "Writer",
  model: { endpoint: "gateway", model: "a-model" },
  agent: {
    kind: "folder",
    files: { "instructions.md": "Be brief.\n", "skills/a.md": "<img src=x onerror=alert(1)>" },
  },
});
const A2A = () => ({
  name: "writer",
  title: "Writer",
  agent: {
    kind: "a2a",
    image: "registry.example/agent:1",
    port: 8080,
    cardPath: "/card",
    healthPath: "/health",
    env: [
      { name: "MODE", value: PLAIN },
      { name: "TOKEN", secret: KEY },
    ],
  },
});

type Form = Record<string, unknown> & { agent: Record<string, unknown> };
let permissions = ALL;
let form: Form;
let version = 1;
let sent: { headers: Headers; body: Form }[] = [];
let refusal: Record<string, unknown> | null = null;
/** A read of the agent answers JSON. */
let json = false;

const cbor = (value: unknown, status = 200) =>
  new Response(new Uint8Array(encode(value)), {
    status,
    headers: { "Content-Type": "application/cbor", ETag: `"${version}"` },
  });
const agent = () => ({
  name: "writer",
  title: "Writer",
  kind: form.agent.kind,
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
  if (pathname === "/v1/me") return cbor({ permissions });
  if (pathname === "/v1/info") {
    const rest = { version: "1", namespace: "agents", offerLabel: "x", reasoningEfforts: [] };
    return cbor({ ...rest, runPodSizeClasses: [], defaults: {}, limits: { maxBodyBytes: 1 } });
  }
  if (pathname === "/v1/models") {
    return cbor({ models: [{ name: "gateway", usedBy: [], representation: {} }] });
  }
  if (pathname === "/v1/secret-keys") {
    return cbor({ offerLabel: "x", keys: [{ externalSecret: "t", ...KEY }] });
  }
  if (pathname === "/v1/policies") return cbor({ policies: [] });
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
  if (json && request.method === "GET") {
    const headers = { "Content-Type": "application/json", ETag: `"${version}"` };
    return new Response(JSON.stringify(agent()), { headers });
  }
  return cbor(agent());
}

beforeEach(() => {
  permissions = ALL;
  form = FOLDER();
  version = 1;
  sent = [];
  refusal = null;
  json = false;
  address.went = [];
  setRuntimeConfig({ platformApiUrl: "https://app.test" });
  resetPlatformMe();
  vi.stubGlobal("fetch", answer);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const open = async (query = "name=writer&edit") => {
  address.query = query;
  render(
    <AdminArea>
      <AgentDetail />
    </AdminArea>,
  );
  await screen.findByRole("button", { name: "Save" });
};
const box = (name: string | RegExp) => screen.getByRole("textbox", { name }) as HTMLInputElement;
const type = (name: string, value: string) => fireEvent.change(box(name), { target: { value } });
const press = (name: string | RegExp) => fireEvent.click(screen.getByRole("button", { name }));
const save = async (times = 1) => {
  press("Save");
  await waitFor(() => expect(sent).toHaveLength(times));
};
/** Somebody else saves before this person does. */
const theySave = (next: Form) => {
  form = next;
  version = 2;
};
const reload = async () => {
  fireEvent.click(await screen.findByRole("button", { name: /Load the new version/ }));
};
const said = () => document.body.textContent ?? "";
const drawn = () =>
  document.body.innerHTML +
  [...document.querySelectorAll("input, textarea, select")]
    .map((i) => (i as HTMLInputElement).value)
    .join(" ");

describe("who is offered what", () => {
  it("offers a new agent of each kind, and Edit on a folder agent", async () => {
    address.query = "";
    render(
      <AdminArea>
        <AgentsList />
      </AdminArea>,
    );
    for (const name of ["New coder", "New folder agent", "New A2A agent"]) {
      expect(await screen.findByRole("link", { name })).toBeTruthy();
    }
    cleanup();
    address.query = "name=writer";
    render(
      <AdminArea>
        <AgentDetail />
      </AdminArea>,
    );
    expect(await screen.findByRole("link", { name: "Edit" })).toBeTruthy();
  });
});

describe("a folder agent", () => {
  it("has a text box for each file, never drawn as HTML, and says the folder's rules", async () => {
    await open();
    expect(box("File instructions.md").value).toBe("Be brief.\n");
    expect(box("File skills/a.md").value).toBe("<img src=x onerror=alert(1)>");
    expect(document.querySelector("img")).toBeNull();
    expect(said()).toMatch(/instructions\.md is needed/);
    expect(said()).toMatch(/no mcp\.json/i);
    expect(said()).toMatch(/at most 1 MiB in all/i);
    expect(said()).toMatch(/names that start with a dot.*deployment/i);
  });

  it("saves without platform:secrets.pick when it names no Secret", async () => {
    permissions = NO_PICK;
    await open();
    type("File instructions.md", "Be long.\n");
    await save();
    expect(sent[0]?.body).toStrictEqual({
      ...FOLDER(),
      agent: {
        kind: "folder",
        files: { ...FOLDER().agent.files, "instructions.md": "Be long.\n" },
      },
    });
  });

  it("adds, renames and removes files", async () => {
    await open();
    type("New file name", "skills/b.md");
    press("Add file");
    type("File skills/b.md", "B");
    type("New name for skills/a.md", "skills/c.md");
    press("Rename skills/a.md");
    press("Remove skills/b.md");
    type("New file name", "instructions.md");
    press("Add file");
    expect(said()).toMatch(/There is a file of that name/);
    await save();
    expect(sent[0]?.body.agent.files).toStrictEqual({
      "instructions.md": "Be brief.\n",
      "skills/c.md": "<img src=x onerror=alert(1)>",
    });
  });

  it("puts a refused file's message at its box", async () => {
    await open();
    refusal = {
      type: "urn:vymalo:agents:problem:validation",
      status: 422,
      errors: [{ field: "agent.files[skills/a.md]", message: "is not part of the folder" }],
    };
    press("Save");
    await screen.findAllByText(/is not part of the folder/);
    expect(box("File skills/a.md").getAttribute("aria-invalid")).toBe("true");
  });

  it("keeps both sides' changes to different files", async () => {
    await open();
    type("File instructions.md", "Mine.\n");
    const theirs = FOLDER();
    theirs.agent.files = { ...theirs.agent.files, "skills/a.md": "theirs" };
    theySave(theirs);
    await save();
    await reload();
    await waitFor(() => expect(box("File skills/a.md").value).toBe("theirs"));
    expect(box("File instructions.md").value).toBe("Mine.\n");
    expect(screen.queryByRole("radio", { name: /Keep mine/ })).toBeNull();
  });

  it("saves with one press when the status moved and the files come back in another order", async () => {
    await open();
    type("File instructions.md", "Be long.\n");
    version = 2;
    // the answer's own order is the wire's: JSON keeps the one written here, CBOR would sort it
    const files = Object.fromEntries(Object.entries(FOLDER().agent.files).reverse());
    form = { ...FOLDER(), agent: { ...FOLDER().agent, files } };
    json = true;
    press("Save");
    await waitFor(() => expect(address.went).toEqual(["/admin/agent?name=writer"]));
    expect(sent.map((one) => one.headers.get("If-Match"))).toEqual(['"1"', '"2"']);
    expect(sent[1]?.body).toStrictEqual(sent[0]?.body);
  });

  it("is created with the files that were written", async () => {
    await open("new=folder");
    type("Name", "writer");
    type("Title", "Writer");
    await screen.findByRole("option", { name: "gateway" });
    fireEvent.change(screen.getByRole("combobox", { name: "Model endpoint" }), {
      target: { value: "gateway" },
    });
    type("Model alias", "a-model");
    type("File instructions.md", "Hello.\n");
    await save();
    expect(sent[0]?.headers.get("If-None-Match")).toBe("*");
    expect(sent[0]?.body).toStrictEqual({
      name: "writer",
      title: "Writer",
      model: { endpoint: "gateway", model: "a-model" },
      agent: { kind: "folder", files: { "instructions.md": "Hello.\n" } },
    });
  });
});

describe("an A2A image", () => {
  beforeEach(() => {
    form = A2A();
  });

  it("hides a loaded plain value and sends it as read", async () => {
    await open();
    expect(drawn()).not.toContain(PLAIN);
    expect(screen.queryByRole("combobox", { name: "Model endpoint" })).toBeNull();
    expect(screen.queryByRole("textbox", { name: "Tool servers" })).toBeNull();
    type("Title", "Better");
    await save();
    expect(sent[0]?.body).toStrictEqual({ ...A2A(), title: "Better" });
  });

  it("takes a new value in place of the hidden one, whatever it looks like", async () => {
    await open();
    press("Replace the value of MODE");
    for (const typed of ["a@b", "x?y#z"]) {
      type("Value of MODE", typed);
      expect(box("Value of MODE").value).toBe(typed);
    }
    await save();
    expect((sent[0] as { body: Form }).body.agent.env).toHaveProperty("0", {
      name: "MODE",
      value: "x?y#z",
    });
  });

  it("asks about a hidden value changed on both sides, and draws nothing of theirs", async () => {
    await open();
    press("Replace the value of MODE");
    type("Value of MODE", "mine");
    const theirs = A2A();
    theirs.agent.env = [
      { name: "MODE", value: "s3cret-theirs" },
      { name: "TOKEN", secret: KEY },
    ];
    theySave(theirs);
    await save();
    await reload();
    const take = await screen.findByRole("radio", {
      name: "Take theirs: A value that is not shown here",
    });
    expect(drawn()).not.toContain("s3cret");
    fireEvent.click(take);
    expect(drawn()).not.toContain("s3cret");
    await save(2);
    expect(sent[1]?.body.agent.env).toStrictEqual(theirs.agent.env);
  });

  it("adds and removes variables", async () => {
    await open();
    press("Remove MODE");
    type("New variable name", "EXTRA");
    press("Add variable");
    type("Value of EXTRA", "1");
    await save();
    expect(sent[0]?.body.agent.env).toStrictEqual([
      { name: "TOKEN", secret: KEY },
      { name: "EXTRA", value: "1" },
    ]);
  });

  it("puts a refused variable's message at that variable", async () => {
    await open();
    refusal = {
      type: "urn:vymalo:agents:problem:validation",
      status: 422,
      errors: [{ field: "agent.env[1].secret", message: "is not an offered Secret key" }],
    };
    press("Save");
    const message = await screen.findAllByText(/is not an offered Secret key/);
    expect(message.map((m) => m.closest("[id]")?.id)).toContain("edit-agent.env[TOKEN]-error");
  });

  it("cannot be saved without platform:secrets.pick when it names a Secret", async () => {
    permissions = NO_PICK;
    await open();
    expect(screen.getByRole("button", { name: "Save" }).hasAttribute("disabled")).toBe(true);
    expect(said()).toContain("platform:secrets.pick");
    press("Remove TOKEN");
    expect(screen.getByRole("button", { name: "Save" }).hasAttribute("disabled")).toBe(false);
  });

  it("says what the image and its variables get", async () => {
    await open();
    expect(said()).toMatch(/serves the agent and reads every variable below/i);
    expect(said()).toMatch(/a secret belongs in a Secret/i);
  });

  it("is created with its image, and no model", async () => {
    await open("new=a2a");
    type("Name", "writer");
    type("Title", "Writer");
    type("Image", "registry.example/agent:2");
    await save();
    expect(sent[0]?.body).toStrictEqual({
      name: "writer",
      title: "Writer",
      agent: { kind: "a2a", image: "registry.example/agent:2" },
    });
  });
});

describe("who may use it", () => {
  it.each([
    ["folder", FOLDER],
    ["A2A", A2A],
  ])("says beside a %s agent's form that more people get in", async (_, made) => {
    form = made();
    await open();
    expect(screen.queryByText(/This lets more people in/)).toBeNull();
    type("Who may use it", "support\n");
    expect(screen.getByText(/This lets more people in/).textContent).toContain("role support.");
    type("Who may use it", "");
    expect(screen.queryByText(/This lets more people in/)).toBeNull();
  });
});

describe("what the A2A form must not lose", () => {
  beforeEach(() => {
    form = A2A();
  });

  it("names the permission a refused save lacked", async () => {
    await open();
    refusal = {
      type: "urn:vymalo:agents:problem:forbidden",
      status: 403,
      permission: "platform:secrets.pick",
    };
    press("Save");
    expect(await screen.findByText(/it needs the permission platform:secrets\.pick/)).toBeTruthy();
  });

  it("offers no new variable beside a list it cannot take apart, and keeps the list", async () => {
    const twice = [
      { name: "MODE", value: "a" },
      { name: "MODE", value: "b" },
    ];
    form.agent.env = twice;
    await open();
    expect(screen.queryByRole("textbox", { name: "New variable name" })).toBeNull();
    type("Title", "Better");
    await save();
    expect(sent[0]?.body.agent.env).toStrictEqual(twice);
  });

  it("forgets the other way of a variable once another version is loaded", async () => {
    await open();
    fireEvent.click(screen.getAllByRole("radio", { name: "From a Secret" })[0] as HTMLElement);
    const theirs = A2A();
    theirs.agent.env = [
      { name: "MODE", value: "their-new" },
      { name: "TOKEN", secret: KEY },
    ];
    theySave(theirs);
    await save();
    await reload();
    fireEvent.click(await screen.findByRole("radio", { name: /Keep mine/ }));
    fireEvent.click(screen.getAllByRole("radio", { name: "Plain value" })[0] as HTMLElement);
    // an empty box to type in, and nothing of the version before it said to be kept
    expect(box("Value of MODE").value).toBe("");
    expect(screen.queryByRole("button", { name: "Replace the value of MODE" })).toBeNull();
  });
});
