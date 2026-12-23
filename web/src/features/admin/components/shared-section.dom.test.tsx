// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import { encode } from "cborg";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPlatformMe } from "@/lib/platform/access";
import { setRuntimeConfig } from "@/lib/runtime-config";
import { PLATFORM_SHARED, SHARED_MEMBERS } from "../../../../mock/platform-shared";
import { SHARED_KINDS, safeUrl } from "../lib/kinds";
import { AdminArea } from "./admin-area";
import { NO_ACCESS_LINE, noSuchLine, UNAVAILABLE_LINE } from "./platform-problem";
import { NOT_USED_LINE, SHARED_GITOPS_LINE, SHARED_YAML_ONLY_LINE } from "./shared-detail";
import { noObjectsLine, YAML_ONLY_ROW } from "./shared-list";
import { SharedSection } from "./shared-section";

const address = vi.hoisted(() => ({ query: "" }));
vi.mock("next/navigation", () => ({
  useSearchParams: () => new URLSearchParams(address.query),
}));

const PLATFORM = "https://app.test";

let asked: string[] = [];
let permissions = ["platform:agents.read"];
/** What the collections answer instead: nothing, or a status of the API's problems. */
let answers: "fixtures" | "empty" | 403 | 503 = "fixtures";

const cbor = (value: unknown, status = 200) =>
  new Response(new Uint8Array(encode(value)), {
    status,
    headers: { "Content-Type": "application/cbor" },
  });

const problem = (status: number, slug: string, more: object = {}) =>
  cbor({ type: `urn:vymalo:agents:problem:${slug}`, status, ...more }, status);

function answer(path: string): Response {
  if (path === "/v1/me") return cbor({ permissions });
  if (answers === 403) return problem(403, "forbidden", { permission: "platform:agents.read" });
  if (answers === 503) return problem(503, "keys-unavailable");
  const [, kind = "", name] = /^\/v1\/([a-z-]+)(?:\/(.+))?$/.exec(path) ?? [];
  const objects = answers === "empty" ? [] : (PLATFORM_SHARED[kind] ?? []);
  if (name === undefined) return cbor({ [SHARED_MEMBERS[kind] ?? kind]: objects });
  const object = objects.find((o) => o.name === name);
  return object ? cbor(object) : problem(404, "not-found");
}

beforeEach(() => {
  asked = [];
  permissions = ["platform:agents.read"];
  answers = "fixtures";
  setRuntimeConfig({ platformApiUrl: PLATFORM });
  resetPlatformMe();
  vi.stubGlobal("fetch", async (input: Request) => {
    const { pathname } = new URL(input.url);
    asked.push(pathname);
    return answer(pathname);
  });
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const open = (slug: string, name?: string) => {
  address.query = name === undefined ? "" : `name=${encodeURIComponent(name)}`;
  render(
    <AdminArea section={slug}>
      <SharedSection slug={slug} />
    </AdminArea>,
  );
};

describe.each(SHARED_KINDS)("$label", (kind) => {
  const objects = PLATFORM_SHARED[kind.slug] ?? [];

  it("lists every object, linked to its page", async () => {
    open(kind.slug);
    for (const object of objects) {
      const link = await screen.findByRole("link", { name: object.title ?? object.name });
      expect(link.getAttribute("href")).toBe(`/admin/${kind.slug}?name=${object.name}`);
    }
    expect(asked).toEqual(["/v1/me", `/v1/${kind.slug}`]);
    expect(screen.getByRole("link", { name: kind.label }).getAttribute("aria-current")).toBe(
      "page",
    );
  });

  it("shows one object", async () => {
    const [first] = objects;
    open(kind.slug, first?.name);
    expect(await screen.findByText("Conditions")).toBeTruthy();
    expect(screen.getByRole("heading", { level: 2 }).textContent).toBe(first?.title ?? first?.name);
    expect(asked).toEqual(["/v1/me", `/v1/${kind.slug}/${first?.name}`]);
  });

  it("says when there are none", async () => {
    answers = "empty";
    open(kind.slug);
    expect(await screen.findByText(noObjectsLine(kind))).toBeTruthy();
  });

  it("shows the API's refusal, never an empty list", async () => {
    answers = 403;
    open(kind.slug);
    expect(await screen.findByText(NO_ACCESS_LINE, { exact: false })).toBeTruthy();
    expect(screen.queryByText(noObjectsLine(kind))).toBeNull();
  });

  it("says when the API cannot answer, and when there is no such object", async () => {
    answers = 503;
    open(kind.slug);
    expect(await screen.findByText(UNAVAILABLE_LINE)).toBeTruthy();
    cleanup();
    answers = "fixtures";
    open(kind.slug, "nobody");
    expect(await screen.findByText(noSuchLine(kind.one))).toBeTruthy();
  });

  it("asks the API nothing without platform:agents.read", async () => {
    permissions = [];
    open(kind.slug);
    expect(await screen.findByText(NO_ACCESS_LINE, { exact: false })).toBeTruthy();
    expect(screen.queryByRole("navigation")).toBeNull();
    expect(asked).toEqual(["/v1/me"]);
  });
});

describe("what one object shows", () => {
  it("names a secret by its Secret and key", async () => {
    open("tool-servers", "search");
    expect(await screen.findByText("Authorization: Secret search-key, key TOKEN")).toBeTruthy();
    expect(screen.getByText("fetch, search and 3 more")).toBeTruthy();
    expect(screen.getByRole("link", { name: "chat" }).getAttribute("href")).toBe(
      "/admin/agent?name=chat",
    );
  });

  it("says when GitOps manages it, and when no form says it", async () => {
    open("policies", "imported");
    expect(await screen.findByText(SHARED_GITOPS_LINE)).toBeTruthy();
    expect(screen.getByText(SHARED_YAML_ONLY_LINE)).toBeTruthy();
    expect(screen.getByText("AccessPolicy spec.rules: no form says it")).toBeTruthy();
    expect(screen.getByText(NOT_USED_LINE)).toBeTruthy();
    cleanup();
    open("policies");
    expect(await screen.findByText(YAML_ONLY_ROW)).toBeTruthy();
  });

  it("asks nothing for a name no object has", async () => {
    open("models", "../secret-keys");
    expect(await screen.findByText(noSuchLine("model"))).toBeTruthy();
    expect(asked).toEqual(["/v1/me"]);
  });

  it.each([
    ["https://host.example/mcp", "https://host.example/mcp"],
    ["https://user:pw@host.example/mcp", "https://host.example/mcp (parts hidden)"],
    ["https://host.example/mcp?key=s3", "https://host.example/mcp (parts hidden)"],
    ["not an address?key=s3", "(hidden)"],
  ])("draws the address %s without what could be a credential", (given, drawn) => {
    expect(safeUrl(given)).toBe(drawn);
  });
});
