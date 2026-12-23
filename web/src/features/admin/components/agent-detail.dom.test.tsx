// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { encode } from "cborg";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPlatformMe } from "@/lib/platform/access";
import { setRuntimeConfig } from "@/lib/runtime-config";
import { detailOf, PLATFORM_AGENTS } from "../../../../mock/platform";
import { AdminArea } from "./admin-area";
import {
  AgentDetail,
  GITOPS_LINE,
  INCOMPLETE_LINE,
  NO_EVENTS_LINE,
  NO_REVISIONS_LINE,
  YAML_ONLY_LINE,
} from "./agent-detail";
import { NO_ACCESS_LINE, NO_AGENT_LINE } from "./platform-problem";

const address = vi.hoisted(() => ({ query: "" }));
vi.mock("next/navigation", () => ({
  useSearchParams: () => new URLSearchParams(address.query),
}));

const PLATFORM = "https://app.test";

let asked: string[] = [];
let permissions = ["platform:agents.read"];
let incomplete = false;

const cbor = (value: unknown, status = 200) =>
  new Response(new Uint8Array(encode(value)), {
    status,
    headers: { "Content-Type": "application/cbor" },
  });

function answer(path: string): Response {
  if (path === "/v1/me") return cbor({ permissions });
  const [, name = "", part] = /^\/v1\/agents\/([^/]+)(\/\w+)?$/.exec(path) ?? [];
  const agent = PLATFORM_AGENTS.find((a) => a.name === name);
  if (!agent) {
    return cbor({ type: "urn:vymalo:agents:problem:not-found", status: 404 }, 404);
  }
  if (part === "/events") return cbor({ events: [], incomplete });
  if (part === "/revisions") return cbor({ revisions: [] });
  if (part === "/yaml") {
    return new Response("kind: AgentService\n", {
      headers: { "Content-Type": "application/yaml" },
    });
  }
  return cbor(detailOf(agent));
}

beforeEach(() => {
  asked = [];
  permissions = ["platform:agents.read"];
  incomplete = false;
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

const open = (name: string) => {
  address.query = `name=${encodeURIComponent(name)}`;
  render(
    <AdminArea>
      <AgentDetail />
    </AdminArea>,
  );
};

const tab = async (name: string) => {
  // Radix selects a tab on the press, not on the click
  fireEvent.mouseDown(await screen.findByRole("tab", { name }), { button: 0 });
};

describe("an agent's page", () => {
  it("shows the status, and reads a tab only when it is opened", async () => {
    open("builder");
    expect(await screen.findByRole("heading", { name: "Builder" })).toBeTruthy();
    expect(screen.getByText("http://builder.agents.svc:8080")).toBeTruthy();
    expect(asked).toEqual(["/v1/me", "/v1/agents/builder"]);
    await tab("Events");
    expect(await screen.findByText(NO_EVENTS_LINE)).toBeTruthy();
    await tab("Revisions");
    expect(await screen.findByText(NO_REVISIONS_LINE)).toBeTruthy();
    await tab("YAML");
    expect(await screen.findByText("kind: AgentService")).toBeTruthy();
    expect(asked.slice(2)).toEqual([
      "/v1/agents/builder/events",
      "/v1/agents/builder/revisions",
      "/v1/agents/builder/yaml",
    ]);
  });

  it("says when the cluster holds more events than were read", async () => {
    incomplete = true;
    open("builder");
    await tab("Events");
    expect(await screen.findByText(INCOMPLETE_LINE)).toBeTruthy();
  });

  it("says when GitOps manages the agent and why it has no form", async () => {
    open("translator");
    expect(await screen.findByText(GITOPS_LINE)).toBeTruthy();
    expect(screen.getByText(YAML_ONLY_LINE)).toBeTruthy();
    expect(screen.getByText("AgentService spec.placement: no form says it")).toBeTruthy();
  });

  it("says when there is no such agent", async () => {
    open("nobody");
    expect(await screen.findByText(NO_AGENT_LINE)).toBeTruthy();
  });

  it.each(["..", "a/b", "", "A"])("asks the API nothing for the name %j", async (name) => {
    open(name);
    expect(await screen.findByText(NO_AGENT_LINE)).toBeTruthy();
    expect(asked).toEqual(["/v1/me"]);
  });

  it("asks for no agent without platform:agents.read", async () => {
    permissions = [];
    open("builder");
    expect(await screen.findByText(NO_ACCESS_LINE, { exact: false })).toBeTruthy();
    expect(asked).toEqual(["/v1/me"]);
  });
});
