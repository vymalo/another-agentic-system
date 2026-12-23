// @vitest-environment jsdom
import { Refine } from "@refinedev/core";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { encode } from "cborg";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPlatformMe } from "@/lib/platform/access";
import type { AgentSummary } from "@/lib/platform/types";
import { setRuntimeConfig } from "@/lib/runtime-config";
import { PLATFORM_AGENTS } from "../../../../mock/platform";
import { AdminArea as Area } from "./admin-area";
import { AgentsList, NO_AGENTS_LINE } from "./agents-list";
import { NO_ACCESS_LINE, UNAVAILABLE_LINE, UNREACHABLE_LINE } from "./platform-problem";

const PLATFORM = "https://app.test";

const AdminArea = () => (
  <Area>
    <AgentsList />
  </Area>
);

/** Every URL the page asked for, by `fetch` or by loading an image (how Refine's telemetry reports). */
let asked: string[] = [];
let answers: Record<string, () => Response> = {};

const cbor = (value: unknown, status = 200) =>
  new Response(new Uint8Array(encode(value)), {
    status,
    headers: { "Content-Type": "application/cbor" },
  });

const me = (permissions: string[]) => () => cbor({ permissions });
const agents = (list: AgentSummary[]) => () => cbor({ agents: list });

beforeEach(() => {
  asked = [];
  answers = {
    "/v1/me": me(["platform:agents.read"]),
    "/v1/agents": agents(PLATFORM_AGENTS),
    "/v1/policies": () => cbor({ policies: [] }),
  };
  setRuntimeConfig({ platformApiUrl: PLATFORM });
  resetPlatformMe();
  vi.stubGlobal("fetch", async (input: Request | string) => {
    const url = typeof input === "string" ? input : input.url;
    asked.push(url);
    const answer = answers[new URL(url, PLATFORM).pathname];
    if (!answer) throw new TypeError("failed to fetch");
    return answer();
  });
  vi.stubGlobal(
    "Image",
    class {
      set src(url: string) {
        asked.push(url);
      }
    },
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("the admin area", () => {
  it("is not found, and asks nothing, with no platformApiUrl", async () => {
    setRuntimeConfig({});
    render(<AdminArea />);
    expect(await screen.findByRole("heading", { name: "Not found" })).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Admin" })).toBeNull();
    expect(asked).toEqual([]);
  });

  it("lists the agents, and asks nobody but the Platform API (no telemetry)", async () => {
    render(<AdminArea />);
    expect(await screen.findByRole("heading", { name: "Release notes" })).toBeTruthy();
    expect(screen.getByText("waiting for the runtime to start")).toBeTruthy();
    expect(screen.getByText("GitOps (read only)")).toBeTruthy();
    expect(screen.getByText("Administrators only")).toBeTruthy();
    expect(asked).toEqual(["me", "agents", "policies"].map((path) => `${PLATFORM}/v1/${path}`));
  });

  it("would see Refine's telemetry if it were on (the test above is not blind)", async () => {
    render(<Refine>{null}</Refine>);
    await waitFor(() => expect(asked.some((u) => u.includes("telemetry"))).toBe(true));
  });

  it("asks for no agents and draws none without platform:agents.read", async () => {
    answers["/v1/me"] = me(["platform:models.read"]);
    render(<AdminArea />);
    expect((await screen.findByText(NO_ACCESS_LINE, { exact: false })).textContent).toContain(
      "platform:agents.read",
    );
    expect(asked).toEqual([`${PLATFORM}/v1/me`]);
  });

  it("says when there is no agent", async () => {
    answers["/v1/agents"] = agents([]);
    render(<AdminArea />);
    expect(await screen.findByText(NO_AGENTS_LINE)).toBeTruthy();
  });

  const problem = (status: number) => () =>
    cbor({ type: "urn:vymalo:agents:problem:x", title: "x", status, detail: "why" }, status);

  it.each([
    [401, "The Platform API did not accept your sign-in."],
    [403, NO_ACCESS_LINE],
    [503, UNAVAILABLE_LINE],
  ])("says what a %i of the list means", async (status, line) => {
    answers["/v1/agents"] = problem(status);
    render(<AdminArea />);
    expect(await screen.findByText(line, { exact: false })).toBeTruthy();
  });

  it("says the API cannot be reached, and reads again when asked", async () => {
    delete answers["/v1/me"];
    render(<AdminArea />);
    expect(await screen.findByText(UNREACHABLE_LINE)).toBeTruthy();
    answers["/v1/me"] = me(["platform:agents.read"]);
    screen.getByRole("button", { name: "Try again" }).click();
    expect(await screen.findByRole("heading", { name: "Release notes" })).toBeTruthy();
  });
});
