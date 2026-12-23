// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { decode, encode } from "cborg";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPlatformMe } from "@/lib/platform/access";
import { setRuntimeConfig } from "@/lib/runtime-config";
import { AdminArea } from "../components/admin-area";
import { SharedSection } from "../components/shared-section";

const address = vi.hoisted(() => ({ query: "", went: [] as string[] }));
vi.mock("next/navigation", () => ({
  useSearchParams: () => new URLSearchParams(address.query),
  useRouter: () => ({ replace: (href: string) => address.went.push(href) }),
}));

const READ = "platform:agents.read";
const UNIVERSE = "platform:tooluniverses.write";
const ROUTE = "platform:routes.write";
const HIDDEN_URL = "https://bot:s3cret@tools.example/mcp?token=s3cret";
const HOST = "bot:s3cret@ghe.example";
let permissions: string[] = [];
let form: Record<string, unknown> = {};
let sent: Record<string, unknown>[] = [];
let refusal: Record<string, unknown> | null = null;

const cbor = (value: unknown, status = 200) =>
  new Response(new Uint8Array(encode(value)), {
    status,
    headers: { "Content-Type": "application/cbor", ETag: '"1"' },
  });

async function answer(request: Request): Promise<Response> {
  const { pathname } = new URL(request.url);
  if (pathname === "/v1/me") return cbor({ permissions });
  const object = {
    name: "big",
    title: null,
    managedBy: "dashboard",
    deleting: false,
    usedBy: [],
    usedByCount: 0,
    representation: { form },
  };
  if (request.method === "PUT" || request.method === "DELETE") {
    if (request.method === "PUT") {
      sent.push(decode(new Uint8Array(await request.arrayBuffer())));
    }
    if (refusal) return cbor(refusal, refusal.status as number);
    if (request.method === "DELETE") return new Response(null, { status: 204 });
  }
  if (pathname === "/v1/tool-universes") return cbor({ toolUniverses: [object] });
  if (pathname === "/v1/routes") return cbor({ routes: [object] });
  return cbor(object);
}

beforeEach(() => {
  permissions = [READ, UNIVERSE, ROUTE];
  form = { name: "big" };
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

const open = (query: string, slug = "tool-universes") => {
  address.query = query;
  return render(
    <AdminArea section={slug}>
      <SharedSection slug={slug} />
    </AdminArea>,
  );
};
const drawn = (view: ReturnType<typeof open>) =>
  view.baseElement.innerHTML +
  [...view.baseElement.querySelectorAll("input, textarea, select")].map(
    (i) => (i as HTMLInputElement).value,
  );
const box = (name: string) => screen.getByRole("textbox", { name }) as HTMLInputElement;
const type = (name: string, value: string) => fireEvent.change(box(name), { target: { value } });
const press = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
const tick = (name: string) => fireEvent.click(screen.getByRole("checkbox", { name }));
const save = async () => {
  press("Save");
  await waitFor(() => expect(sent).toHaveLength(1));
};
const edit = async (slug = "tool-universes") => {
  const view = open("name=big&edit", slug);
  await screen.findByRole("button", { name: "Save" });
  return view;
};

describe("who may change tool universes and routes", () => {
  it.each([
    ["tool-universes", UNIVERSE, ROUTE],
    ["routes", ROUTE, UNIVERSE],
  ])("%s needs its own permission", async (slug, own, other) => {
    form = slug === "routes" ? { name: "big", agent: "a", provider: "p", hostnames: [] } : form;
    permissions = [READ, other];
    open("name=big&edit", slug);
    await screen.findByRole("heading", { name: "big" });
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.queryByRole("button", { name: "Delete" })).toBeNull();
    cleanup();
    resetPlatformMe();
    permissions = [READ, own];
    open("name=big", slug);
    expect(await screen.findByRole("link", { name: "Edit" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Delete" })).toBeTruthy();
  });
});

describe("an address that could hold a credential", () => {
  beforeEach(() => {
    form = {
      name: "big",
      githubMcp: { sidecar: true, port: 8082, host: HOST },
      mcpServers: { docs: { url: HIDDEN_URL, optional: false, files: false, include: [] } },
    };
  });

  it.each(["name=big", "", "name=big&edit"])("is never on the screen (%j)", async (query) => {
    const view = open(query);
    await screen.findByText(query === "name=big&edit" ? /saved as it is unless/ : /docs/);
    expect(drawn(view)).not.toContain("s3cret");
  });

  it("is kept unless replaced whole", async () => {
    await edit();
    tick("Allow plain http:// addresses");
    await save();
    expect(sent[0]?.mcpServers).toStrictEqual(form.mcpServers);
    expect(sent[0]?.githubMcp).toStrictEqual(form.githubMcp);
    cleanup();
    sent = [];
    await edit();
    press("Replace the address");
    type("Address", "https://tools.example/mcp");
    await save();
    expect((sent[0]?.mcpServers as Record<string, { url: string }> | undefined)?.docs?.url).toBe(
      "https://tools.example/mcp",
    );
  });

  it("is not said in a conflict", async () => {
    const view = await edit();
    refusal = { type: "urn:vymalo:agents:problem:stale", status: 412 };
    tick("Allow plain http:// addresses");
    press("Save");
    form = { ...form, mcpServers: { docs: { url: `${HIDDEN_URL}2` } } };
    fireEvent.click(await screen.findByRole("button", { name: /Load/ }));
    await screen.findByRole("button", { name: "Save" });
    await waitFor(() => expect(screen.queryByRole("button", { name: /Load/ })).toBeNull());
    expect(drawn(view)).not.toContain("s3cret");
  });
});

describe("what a choice opens", () => {
  it("is said beside each box of a universe", async () => {
    form = { name: "big", mcpServers: { docs: { provider: "search" } } };
    await edit();
    const said = document.body.textContent ?? "";
    for (const words of [
      /every server of these universes comes with this one/i,
      /read-only GitHub tool server/i,
      /every MCP server of an agent/i,
      /unencrypted/i,
      /every tool the tool server offers/i,
      /shared with the person/i,
      /loaded for every run/i,
      /the agents call this address/i,
    ]) {
      expect(said).toMatch(words);
    }
  });

  it("is said beside each box of a route", async () => {
    form = { name: "big", agent: "chat", provider: "external", hostnames: ["a.example.com"] };
    await edit("routes");
    const said = document.body.textContent ?? "";
    for (const words of [
      /anyone who can reach these names reaches the agent/i,
      /beyond the cluster's own network/i,
      /off does not by itself keep it inside/i,
      /never its contents/i,
    ]) {
      expect(said).toMatch(words);
    }
  });
});

describe("a tool universe", () => {
  beforeEach(() => {
    form = {
      name: "big",
      extends: ["base"],
      mcpServers: { search: { provider: "search", optional: false, files: false, include: [] } },
      allowInsecureHttp: false,
    };
  });

  it("adds a server by name, and sends its lines without the blank ones", async () => {
    await edit();
    type("New server name", "Not Ok");
    press("Add server");
    expect(screen.getByRole("alert").textContent).toMatch(/lower-case/);
    type("New server name", "docs");
    press("Add server");
    const addresses = screen.getAllByRole("textbox", { name: "Address" });
    fireEvent.change(addresses[1] as HTMLElement, {
      target: { value: "https://docs.example.com/mcp" },
    });
    const words = screen.getAllByRole("textbox", { name: "Words that load it" });
    fireEvent.change(words[1] as HTMLElement, { target: { value: "docs\n\n manual " } });
    await save();
    expect(sent[0]?.mcpServers).toStrictEqual({
      search: (form.mcpServers as Record<string, unknown>).search,
      docs: { url: "https://docs.example.com/mcp", when: { keywords: ["docs", "manual"] } },
    });
  });

  it("marks no box wrong while the API has said nothing", async () => {
    await edit();
    expect(box("Address").getAttribute("aria-invalid")).toBeNull();
  });

  it("removes `when` with its last word", async () => {
    form = { name: "big", mcpServers: { search: { provider: "s", when: { keywords: ["a"] } } } };
    await edit();
    type("Words that load it", "");
    await save();
    expect(sent[0]?.mcpServers).toStrictEqual({ search: { provider: "s" } });
  });

  it("turns the sidecar off again without leaving a member that was never there", async () => {
    await edit();
    tick("GitHub tool sidecar");
    tick("GitHub tool sidecar");
    tick("Allow plain http:// addresses");
    await save();
    expect("githubMcp" in (sent[0] ?? {})).toBe(false);
  });

  it("keeps a member that was there, with the sidecar off", async () => {
    form = { name: "big", githubMcp: { sidecar: true, port: 9000 } };
    await edit();
    tick("GitHub tool sidecar");
    await save();
    expect(sent[0]?.githubMcp).toStrictEqual({ sidecar: false, port: 9000 });
  });

  it("puts each error of a composition at its box", async () => {
    await edit();
    refusal = {
      type: "urn:vymalo:agents:problem:validation",
      status: 422,
      errors: [
        { field: "extends[0]", message: "was not found" },
        { field: "mcpServers[search]", message: "has exactly one of provider and url" },
        { field: "mcpServers[search].include[0]", message: "is 1 to 64 characters" },
        { field: "", message: "the universe child would be refused" },
      ],
    };
    tick("Allow plain http:// addresses");
    press("Save");
    await screen.findByText(/would be refused/);
    expect(box("Builds on").getAttribute("aria-invalid")).toBe("true");
    expect(screen.getByText("has exactly one of provider and url")).toBeTruthy();
    expect(screen.getByText("is 1 to 64 characters")).toBeTruthy();
  });

  it("does not call a universe that extends it an agent", async () => {
    open("name=big");
    fireEvent.click(await screen.findByRole("button", { name: "Delete" }));
    refusal = {
      type: "urn:vymalo:agents:problem:referenced",
      status: 409,
      detail: "ToolUniverse big is still used by child",
      agents: ["child"],
    };
    fireEvent.change(screen.getByRole("textbox", { name: /to confirm/ }), {
      target: { value: "big" },
    });
    fireEvent.click(screen.getAllByRole("button", { name: "Delete" }).at(-1) as HTMLElement);
    await screen.findByText(/used by child/);
    expect(screen.queryByRole("link", { name: "child" })).toBeNull();
    expect(screen.getByText(/agents or tool universes/i)).toBeTruthy();
  });
});

describe("a new route", () => {
  it("is sent with its names, and no TLS Secret when none is given", async () => {
    open("new", "routes");
    await screen.findByRole("button", { name: "Save" });
    type("Name", "chat");
    type("Agent", "chat");
    type("Route provider", "external");
    type("Hostnames", "a.example.com\n\nb.example.com");
    type("TLS Secret", "x");
    type("TLS Secret", "");
    await save();
    expect(sent[0]).toStrictEqual({
      name: "chat",
      agent: "chat",
      provider: "external",
      hostnames: ["a.example.com", "b.example.com"],
      public: false,
    });
  });
});

describe("the focus after Remove", () => {
  const focused = () => document.activeElement?.textContent;

  it("goes to the next row's button, then to Add", async () => {
    form = {
      name: "big",
      mcpServers: { a: { provider: "a" }, b: { provider: "b" }, c: { provider: "c" } },
    };
    await edit();
    press("Remove server b");
    await waitFor(() => expect(focused()).toBe("Remove server c"));
    press("Remove server c");
    await waitFor(() => expect(focused()).toBe("Add server"));
    press("Remove server a");
    await waitFor(() => expect(focused()).toBe("Add server"));
  });

  it("does the same in a list of rows and in headers", async () => {
    permissions = [READ, "platform:environments.write"];
    const volume = (name: string) => ({ name, scope: "agent", mountPath: `/${name}` });
    form = { name: "big", volumes: [volume("x"), volume("y")] };
    await edit("environments");
    press("Remove volume x");
    await waitFor(() => expect(focused()).toBe("Remove volume y"));
    press("Remove volume y");
    await waitFor(() => expect(focused()).toBe("Add volume"));
    cleanup();
    resetPlatformMe();
    permissions = [READ, "platform:toolproviders.write", "platform:secrets.pick"];
    const header = { secret: { secret: "s", key: "k" } };
    form = { name: "big", url: "https://a.example/mcp", headers: { One: header, Two: header } };
    await edit("tool-servers");
    press("Remove One");
    await waitFor(() => expect(focused()).toBe("Remove Two"));
    press("Remove Two");
    await waitFor(() => expect(focused()).toBe("Add header"));
  });
});
