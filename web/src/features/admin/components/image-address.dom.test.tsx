// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import { encode } from "cborg";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { resetPlatformMe } from "@/lib/platform/access";
import { setRuntimeConfig } from "@/lib/runtime-config";
import { safeImage, safeUrl } from "../lib/kinds";
import { AdminArea } from "./admin-area";
import { SharedSection } from "./shared-section";

const address = vi.hoisted(() => ({ query: "" }));
vi.mock("next/navigation", () => ({
  useSearchParams: () => new URLSearchParams(address.query),
}));

let ref = "";

const cbor = (value: unknown) =>
  new Response(new Uint8Array(encode(value)), {
    headers: { "Content-Type": "application/cbor" },
  });

beforeEach(() => {
  ref = "bot:s3cret@registry.example/agent:1";
  setRuntimeConfig({ platformApiUrl: "https://app.test" });
  resetPlatformMe();
  vi.stubGlobal("fetch", async (request: Request) => {
    const { pathname } = new URL(request.url);
    if (pathname === "/v1/me") return cbor({ permissions: ["platform:agents.read"] });
    const object = {
      name: "big",
      title: null,
      managedBy: "dashboard",
      deleting: false,
      usedBy: [],
      usedByCount: 0,
      representation: { form: { name: "big", image: { ref }, volumes: [] } },
    };
    return cbor(pathname === "/v1/environments" ? { environments: [object] } : object);
  });
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("an image address that holds a user name", () => {
  it.each(["", "name=big"])("is never on the screen (%j)", async (query) => {
    address.query = query;
    const view = render(
      <AdminArea section="environments">
        <SharedSection slug="environments" />
      </AdminArea>,
    );
    await screen.findByText("(hidden)");
    expect(view.baseElement.innerHTML).not.toContain("s3cret");
  });

  it("is drawn only when it is a plain reference", () => {
    for (const plain of ["registry.example:5000/a/b:1.2", `r.example/a@sha256:${"a".repeat(64)}`]) {
      expect(safeImage(plain)).toBe(plain);
    }
    for (const other of ["u:p@r.example/a", "https://u:p@r.example/a", "r.example/a?token=x"]) {
      expect(safeImage(other)).toBe("(hidden)");
    }
  });
});

describe("an address that is not http and holds a user name", () => {
  it("is not drawn: `user:password@host` reads as a scheme", () => {
    expect(safeUrl("u:s3cret@ghe.example")).toBe("(hidden)");
    expect(safeUrl("ghe.example:8443")).toBe("ghe.example:8443");
  });
});

describe("a GitHub host of a tool universe that holds a user name", () => {
  it("is never on the screen", async () => {
    address.query = "name=big";
    ref = "";
    vi.stubGlobal("fetch", async (request: Request) => {
      const { pathname } = new URL(request.url);
      if (pathname === "/v1/me") return cbor({ permissions: ["platform:agents.read"] });
      const form = { name: "big", githubMcp: { sidecar: true, host: "bot:s3cret@ghe.example" } };
      const object = {
        name: "big",
        title: null,
        managedBy: "dashboard",
        deleting: false,
        usedBy: [],
        usedByCount: 0,
        representation: { form },
      };
      return cbor(object);
    });
    const view = render(
      <AdminArea section="tool-universes">
        <SharedSection slug="tool-universes" />
      </AdminArea>,
    );
    await screen.findByText(/host \(hidden\)/);
    expect(view.baseElement.innerHTML).not.toContain("s3cret");
  });
});
