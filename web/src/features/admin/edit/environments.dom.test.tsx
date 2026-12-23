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
const PUSHED = "bot:s3cret@registry.example/agent:1";
let permissions: string[] = [];
let form: Record<string, unknown> = {};
let sent: Record<string, unknown>[] = [];
let errors: { field: string; message: string }[] = [];

const cbor = (value: unknown) =>
  new Response(new Uint8Array(encode(value)), {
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
  if (request.method === "PUT") {
    sent.push(decode(new Uint8Array(await request.arrayBuffer())));
    if (errors.length > 0) {
      const problem = { type: "urn:vymalo:agents:problem:validation", status: 422, errors };
      return new Response(new Uint8Array(encode(problem)), {
        status: 422,
        headers: { "Content-Type": "application/cbor" },
      });
    }
  }
  if (pathname === "/v1/environments") return cbor({ environments: [object] });
  return cbor(object);
}

beforeEach(() => {
  permissions = [READ, "platform:environments.write"];
  form = { name: "big", image: { ref: PUSHED }, volumes: [] };
  sent = [];
  errors = [];
  address.went = [];
  setRuntimeConfig({ platformApiUrl: "https://app.test" });
  resetPlatformMe();
  vi.stubGlobal("fetch", answer);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const open = (query: string, slug = "environments") => {
  address.query = query;
  return render(
    <AdminArea section={slug}>
      <SharedSection slug={slug} />
    </AdminArea>,
  );
};
const drawn = (view: ReturnType<typeof open>) =>
  view.container.innerHTML +
  [...view.container.querySelectorAll("input, textarea, select")].map(
    (i) => (i as HTMLInputElement).value,
  );

describe("who may change environments and security profiles", () => {
  it.each([
    ["environments", "platform:environments.write", "platform:securityprofiles.write"],
    ["security-profiles", "platform:securityprofiles.write", "platform:environments.write"],
  ])("%s needs %s", async (slug, own, other) => {
    form = slug === "environments" ? { name: "big", volumes: [] } : { name: "big", title: "Big" };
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

describe("an image address that holds a user name", () => {
  it.each(["name=big", "", "name=big&edit"])("is never on the screen (%j)", async (query) => {
    const view = open(query);
    await screen.findByText(query === "name=big&edit" ? /is not shown/ : /hidden/);
    expect(drawn(view)).not.toContain("s3cret");
  });

  it("is kept unless replaced whole", async () => {
    open("name=big&edit");
    await screen.findByRole("button", { name: "Replace the image" });
    fireEvent.change(screen.getByRole("textbox", { name: "Cache claim" }), {
      target: { value: "cache" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]?.image).toStrictEqual({ ref: PUSHED });
    cleanup();
    sent = [];
    open("name=big&edit");
    fireEvent.click(await screen.findByRole("button", { name: "Replace the image" }));
    fireEvent.change(screen.getByRole("textbox", { name: "Image" }), {
      target: { value: "registry.example/agent:2" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]?.image).toStrictEqual({ ref: "registry.example/agent:2" });
  });
});

const box = (name: string) => screen.getByRole("textbox", { name }) as HTMLInputElement;
const type = (name: string, value: string) => fireEvent.change(box(name), { target: { value } });
const press = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
const volume = {
  name: "data",
  scope: "agent",
  mountPath: "/data",
  source: { persistent: { size: "1Gi", accessModes: ["ReadWriteMany"] } },
};

describe("an emptied image", () => {
  it("is not sent: the operator's default applies", async () => {
    form = { name: "big", image: { ref: "registry.example/agent:1" }, volumes: [] };
    open("name=big&edit");
    await screen.findByRole("textbox", { name: "Image" });
    type("Image", "");
    press("Save");
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toStrictEqual({ name: "big", volumes: [] });
  });
});

describe("an environment", () => {
  beforeEach(() => {
    form = {
      name: "big",
      resources: { limits: { memory: "1Gi", "nvidia.com/gpu": "1" } },
      volumes: [volume],
    };
  });
  const edit = async () => {
    open("name=big&edit");
    await screen.findByRole("textbox", { name: "Cache claim" });
  };

  it("names what it does not draw, at any depth, and sends it back", async () => {
    await edit();
    expect(screen.getByText(/not shown here:/).textContent).toContain(
      "resources.limits.nvidia.com/gpu, volumes[data].source.persistent.accessModes",
    );
    type("CPU limit", "2");
    type("Memory limit", "");
    type("Size", "2Gi");
    press("Save");
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toStrictEqual({
      name: "big",
      resources: { limits: { cpu: "2", "nvidia.com/gpu": "1" } },
      volumes: [
        {
          ...volume,
          source: { persistent: { size: "2Gi", accessModes: ["ReadWriteMany"] } },
        },
      ],
    });
  });

  it("adds and removes rows", async () => {
    await edit();
    press("Remove volume data");
    press("Add token");
    type("Name", "api");
    type("Audience", "https://issuer.example");
    type("Mount path", "/var/token");
    press("Save");
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]?.volumes).toEqual([]);
    expect(sent[0]?.audienceTokens).toEqual([
      {
        name: "api",
        audience: "https://issuer.example",
        expirationSeconds: 3600,
        mountPath: "/var/token",
      },
    ]);
  });

  it("shows a nested message at its box", async () => {
    errors = [
      { field: "volumes[data].mountPath", message: "an absolute path" },
      { field: "resources.limits.memory", message: "is not a quantity" },
      { field: "volumes[data]", message: "two volumes have this name" },
    ];
    await edit();
    press("Save");
    await screen.findByRole("alert");
    for (const [name, message] of [
      ["Mount path", "an absolute path"],
      ["Memory limit", "is not a quantity"],
    ] as const) {
      const id = box(name).getAttribute("aria-describedby") as string;
      expect(document.getElementById(id)?.textContent).toBe(message);
    }
    expect(screen.getAllByText("two volumes have this name")).toHaveLength(1);
    expect(screen.getAllByText(/an absolute path/)).toHaveLength(1);
  });
});

describe("a security profile", () => {
  it("has no control that loosens the hardening, and says what off weakens", async () => {
    permissions = [READ, "platform:securityprofiles.write"];
    form = { name: "big", title: "Big", privileged: false, images: { requireDigest: true } };
    open("name=big&edit", "security-profiles");
    await screen.findByRole("textbox", { name: "Title" });
    expect(screen.getByText(/A profile cannot loosen this/)).toBeTruthy();
    expect(screen.getAllByRole("checkbox")).toHaveLength(1);
    expect(screen.queryByText(/^Off:/)).toBeNull();
    fireEvent.click(screen.getByRole("checkbox", { name: "Images need a digest" }));
    expect(screen.getByText(/^Off: agents may run an image/)).toBeTruthy();
    fireEvent.change(screen.getByRole("spinbutton", { name: "Runs as user" }), {
      target: { value: "1234" },
    });
    press("Save");
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toStrictEqual({
      name: "big",
      title: "Big",
      privileged: false,
      images: { requireDigest: false },
      runAsUser: 1234,
    });
  });
});
