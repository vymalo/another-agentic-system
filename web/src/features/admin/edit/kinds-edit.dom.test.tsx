// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { decode, encode } from "cborg";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPlatformMe } from "@/lib/platform/access";
import { setRuntimeConfig } from "@/lib/runtime-config";
import { SECRET_KEYS } from "../../../../mock/platform-write";
import { AdminArea } from "../components/admin-area";
import { NEEDS_PICK_LINE } from "../components/shared-detail";
import { SharedSection } from "../components/shared-section";
import { UNDRAWN_LINE } from "./edit-page";
import { HIDDEN_LINE } from "./fields";
import { BAD_HEADER_LINE, HIDDEN_PREFIX_LINE } from "./headers";

const address = vi.hoisted(() => ({ query: "", went: [] as string[] }));
vi.mock("next/navigation", () => ({
  useSearchParams: () => new URLSearchParams(address.query),
  useRouter: () => ({ replace: (href: string) => address.went.push(href) }),
}));

const READ = "platform:agents.read";
const SERVERS = [READ, "platform:toolproviders.write", "platform:secrets.pick"];
const serverForm = {
  name: "search",
  title: "Search",
  url: "https://s.example/mcp",
  headers: {
    Authorization: {
      prefix: "Bearer ",
      secret: { secret: "agent-models", key: "GATEWAY_API_KEY" },
    },
  },
  tools: ["search"],
  optional: true,
  files: false,
  when: { keywords: ["look up"] },
};
let permissions = SERVERS;
let form: Record<string, unknown> = {};
let version = 1;
let sent: Record<string, unknown>[] = [];
let refuse: { status: number; slug: string; errors?: object[] } | null = null;

const cbor = (value: unknown, status = 200) =>
  new Response(new Uint8Array(encode(value)), {
    status,
    headers: { "Content-Type": "application/cbor", ETag: `"${version}"` },
  });

async function answer(request: Request): Promise<Response> {
  const { pathname } = new URL(request.url);
  if (pathname === "/v1/me") return cbor({ permissions });
  if (pathname === "/v1/secret-keys") return cbor({ offerLabel: "o", keys: SECRET_KEYS });
  const object = () => ({
    name: form.name,
    title: form.title,
    managedBy: "dashboard",
    deleting: false,
    usedBy: [],
    usedByCount: 0,
    representation: { form },
  });
  if (request.method === "PUT") {
    sent.push(decode(new Uint8Array(await request.arrayBuffer())));
    if (refuse) {
      const { status, slug, ...more } = refuse;
      return cbor(
        { type: `urn:vymalo:agents:problem:${slug}`, status, detail: slug, ...more },
        status,
      );
    }
    form = sent.at(-1) as Record<string, unknown>;
  }
  return cbor(object());
}

beforeEach(() => {
  permissions = SERVERS;
  form = structuredClone(serverForm);
  version = 1;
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

const open = (slug: string, query: string) => {
  address.query = query;
  return render(
    <AdminArea section={slug}>
      <SharedSection slug={slug} />
    </AdminArea>,
  );
};
const server = async () => {
  const view = open("tool-servers", "name=search&edit");
  await screen.findByRole("textbox", { name: "Title" });
  return view;
};
const box = (name: string | RegExp) => screen.getByRole("textbox", { name }) as HTMLInputElement;
const type = (name: string | RegExp, value: string) =>
  fireEvent.change(box(name), { target: { value } });
const press = (name: string | RegExp) => fireEvent.click(screen.getByRole("button", { name }));
const saved = async () => {
  press("Save");
  await waitFor(() => expect(sent.length).toBeGreaterThan(0));
  return sent.at(-1) as Record<string, unknown>;
};

describe("a tool server", () => {
  it("is sent back whole, with the members the page cannot draw named", async () => {
    form.addedLater = { a: 1 };
    await server();
    expect(screen.getByText(`${UNDRAWN_LINE} addedLater.`)).toBeTruthy();
    type("Tools", "search\n\nfetch");
    fireEvent.click(screen.getByRole("checkbox", { name: /starts without it/ }));
    expect(await saved()).toStrictEqual({
      ...serverForm,
      addedLater: { a: 1 },
      tools: ["search", "fetch"],
      optional: false,
    });
  });

  it("leaves `when` out once it names no word", async () => {
    await server();
    type("Load for tasks that mention", "");
    expect("when" in (await saved())).toBe(false);
  });

  it("adds and removes headers, whose value is only ever a picked key", async () => {
    const view = await server();
    expect(view.container.querySelector("input[type=password]")).toBeNull();
    type("New header name", "bad name");
    press("Add header");
    expect(screen.getByText(BAD_HEADER_LINE)).toBeTruthy();
    type("New header name", "authorization");
    press("Add header");
    expect(screen.getByText(BAD_HEADER_LINE)).toBeTruthy();
    type("New header name", "X-Api-Key");
    fireEvent.keyDown(box("New header name"), { key: "Enter" });
    expect(sent).toEqual([]);
    fireEvent.change(await screen.findByRole("combobox", { name: "Secret key for X-Api-Key" }), {
      target: { value: JSON.stringify({ secret: "local-model", key: "URL" }) },
    });
    press("Remove Authorization");
    expect((await saved()).headers).toStrictEqual({
      "X-Api-Key": { prefix: null, secret: { secret: "local-model", key: "URL" } },
    });
  });

  it("never draws a credential in the URL or in a prefix, and keeps both", async () => {
    form.url = "https://u:s3cret@s.example/mcp";
    form.headers = {
      Authorization: { prefix: "tok_PASTED", secret: { secret: "agent-models", key: "K" } },
    };
    const view = await server();
    const drawn = () =>
      view.container.innerHTML +
      [...view.container.querySelectorAll("input, select")].map(
        (i) => (i as HTMLInputElement).value,
      );
    expect(drawn()).not.toContain("s3cret");
    expect(drawn()).not.toContain("tok_PASTED");
    expect(screen.getByText(HIDDEN_LINE)).toBeTruthy();
    expect(screen.getByText(HIDDEN_PREFIX_LINE)).toBeTruthy();
    type("Title", "Renamed");
    const body = await saved();
    expect(body.url).toBe("https://u:s3cret@s.example/mcp");
    expect(body.headers).toStrictEqual(form.headers);
  });

  it("shows a nested message at its row", async () => {
    refuse = {
      status: 422,
      slug: "validation",
      errors: [
        { field: "headers[Authorization].secret", message: "is not an offered key" },
        { field: "when.keywords[0]", message: "is too long" },
      ],
    };
    await server();
    press("Save");
    const picker = await screen.findByRole("combobox", { name: "Secret key for Authorization" });
    const id = picker.getAttribute("aria-describedby") as string;
    expect(document.getElementById(id)?.textContent).toBe("is not an offered key");
    expect(screen.getByText("when.keywords[0]: is too long")).toBeTruthy();
    expect(screen.getAllByText(/is not an offered key/)).toHaveLength(1);
  });

  it("says nested values in words in a conflict", async () => {
    refuse = { status: 412, slug: "stale" };
    await server();
    press("Remove Authorization");
    type("Load for tasks that mention", "mine");
    form = {
      ...serverForm,
      headers: { "X-Other": { prefix: "tok_PASTED", secret: { secret: "a", key: "b" } } },
      when: { keywords: ["theirs"] },
    };
    version = 2;
    press("Save");
    fireEvent.click(await screen.findByRole("button", { name: /Load the new version/ }));
    expect(await screen.findByRole("radio", { name: "Keep mine: Nothing" })).toBeTruthy();
    expect(
      screen.getByRole("radio", { name: "Take theirs: X-Other: (hidden prefix) Secret a, key b" }),
    ).toBeTruthy();
    expect(screen.getByRole("radio", { name: "Take theirs: theirs" })).toBeTruthy();
  });

  it("with headers is read only without platform:secrets.pick, and editable without any", async () => {
    permissions = [READ, "platform:toolproviders.write"];
    open("tool-servers", "name=search&edit");
    expect(await screen.findByText(NEEDS_PICK_LINE)).toBeTruthy();
    expect(screen.queryByRole("textbox")).toBeNull();
    cleanup();
    form.headers = {};
    await server();
    expect(screen.queryByRole("textbox", { name: "New header name" })).toBeNull();
  });
});

describe("a policy", () => {
  beforeEach(() => {
    form = { name: "developers", title: "Developers", audience: ["developers"] };
  });

  it("is only offered with platform:policies.write", async () => {
    open("policies", "name=developers&edit");
    await screen.findByRole("heading", { name: "Developers" });
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.queryByRole("button", { name: "Delete" })).toBeNull();
  });

  it("saves its audience, and shows a nested message at it", async () => {
    permissions = [READ, "platform:policies.write"];
    refuse = {
      status: 422,
      slug: "validation",
      errors: [{ field: "audience[1]", message: "has a space" }],
    };
    open("policies", "name=developers&edit");
    await screen.findByRole("textbox", { name: "Title" });
    type("Audience", "developers\nops team");
    expect((await saved()).audience).toEqual(["developers", "ops team"]);
    expect(await screen.findByText("audience[1]: has a space")).toBeTruthy();
  });
});
