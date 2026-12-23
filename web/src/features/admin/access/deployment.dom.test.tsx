// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import { encode } from "cborg";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPlatformMe } from "@/lib/platform/access";
import { setRuntimeConfig } from "@/lib/runtime-config";
import { AdminArea } from "../components/admin-area";
import { Deployment } from "./deployment";

vi.mock("next/navigation", () => ({ useRouter: () => ({ replace: () => {} }) }));

let permissions: string[] = [];
let defaults: Record<string, unknown> = {};
let asked: string[] = [];

const cbor = (value: unknown) =>
  new Response(new Uint8Array(encode(value)), {
    headers: { "Content-Type": "application/cbor" },
  });

async function answer(request: Request): Promise<Response> {
  const { pathname } = new URL(request.url);
  asked.push(pathname);
  if (pathname === "/v1/me") return cbor({ permissions });
  return cbor({
    version: "9.8.7",
    namespace: "agents",
    offerLabel: "agents.vymalo.com/offer",
    defaults,
    runPodSizeClasses: [],
    reasoningEfforts: ["low", "high"],
    limits: { maxBodyBytes: 2097152 },
  });
}

beforeEach(() => {
  permissions = ["platform:agents.read"];
  defaults = {
    a2aBearer: { name: "agent-a2a", key: "AGENT_TOKEN" },
    allowedImageRegistries: null,
    store: { secretRef: { name: "{name}-ledger", key: "URL" } },
    maxAccessTier: "auto",
    coder: {
      allowedRepoHosts: ["git.example", "bot:hunter2@ghe.example"],
      githubApiUrl: "https://bot:hunter2@ghe.example/api?token=hunter2",
      githubMcp: { host: "http://bot:hunter2@mcp.example", port: 8080 },
    },
    folder: {
      extraEnv: { HTTPS_PROXY: "http://bot:hunter2@proxy.example" },
      files: { ".note": "hunter2" },
      secretEnv: [{ name: "TOKEN", secretRef: { name: "agent-env", key: "TOKEN" } }],
    },
  };
  asked = [];
  setRuntimeConfig({ platformApiUrl: "https://app.test" });
  resetPlatformMe();
  vi.stubGlobal("fetch", answer);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const open = () =>
  render(
    <AdminArea section="deployment">
      <Deployment />
    </AdminArea>,
  );

describe("the deployment page", () => {
  it("says what the deployment offers, and no credential or value of a variable", async () => {
    const view = open();
    expect(await screen.findByText("9.8.7")).toBeTruthy();
    const text = view.baseElement.innerHTML;
    for (const words of [
      "Any registry, with a tag or a digest",
      "None: no run pods",
      "low, high",
      "Secret agent-a2a, key AGENT_TOKEN",
      "A Secret per agent: {name}-ledger, key URL",
      "HTTPS_PROXY",
      "TOKEN from Secret agent-env, key TOKEN",
      "git.example",
      ".note",
    ]) {
      expect(text).toContain(words);
    }
    expect(text).not.toContain("hunter2");
  });

  it("tells an empty list of registries from none configured", async () => {
    defaults.allowedImageRegistries = [];
    open();
    expect(await screen.findByText("None: no agent may name its own image")).toBeTruthy();
  });

  it("is not offered without the permission, and asks nothing", async () => {
    permissions = [];
    open();
    expect(await screen.findByText(/You do not have access/)).toBeTruthy();
    expect(screen.queryByRole("link", { name: "Deployment" })).toBeNull();
    expect(asked).toEqual(["/v1/me"]);
  });
});
