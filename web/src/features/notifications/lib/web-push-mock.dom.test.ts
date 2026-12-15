// @vitest-environment jsdom
import type { AddressInfo } from "node:net";
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { overRpc } from "../../../../mock/rpc-client";
import { createMockServer } from "../../../../mock/server";

/*
 * The web's push client against the mock orchestrator (ADR 0077): the generated client's real calls, so what the web sends
 * is what `devices.ts` of the mock validates (it validates what the orchestrator does), and the answers are read back the
 * way the pages read them. Only the browser is replaced: a fake service worker, push manager and permission.
 */
const server = createMockServer({ stepMs: 5, keepaliveMs: 50 });
let base = "";
const realFetch = globalThis.fetch;
const mockFetch = overRpc(realFetch);
const RealRequest = globalThis.Request;
let web: typeof import("./web-push");
let client: typeof import("@/lib/api/client");

const MOCK_KEY =
  "BEl62iUYgUivxIkv69yViEuiBIa-Ib9-SkvMeAtA3LFgDzkrxZJjSgSnfckjBJuBkr3qBUYIHBQFLXYp5Nksh8U";

beforeAll(async () => {
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  const abs = (input: unknown) =>
    typeof input === "string" && input.startsWith("/") ? base + input : input;
  globalThis.Request = class extends RealRequest {
    constructor(input: RequestInfo | URL, init?: RequestInit) {
      super(abs(input) as RequestInfo, init);
    }
  } as typeof Request;
  globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) =>
    realFetch(
      input instanceof Request ? input : (abs(input) as RequestInfo),
      init,
    )) as typeof fetch;
  web = await import("./web-push");
  client = await import("@/lib/api/client");
});
afterAll(async () => {
  globalThis.fetch = realFetch;
  globalThis.Request = RealRequest;
  server.closeAllConnections();
  await new Promise<void>((r) => server.close(() => r()));
});
beforeEach(() => localStorage.clear());
afterEach(async () => {
  localStorage.clear();
  await mockFetch(`${base}/__mock/reset`, { method: "POST" });
});

const configure = (rules: Record<string, unknown>) =>
  mockFetch(`${base}/__mock/devices`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(rules),
  });

function browser(endpoint = "https://push.example.test/send/one") {
  let permission: NotificationPermission = "default";
  const sub = {
    endpoint,
    options: { applicationServerKey: web.fromBase64Url(MOCK_KEY).buffer },
    toJSON: () => ({
      endpoint,
      keys: {
        p256dh:
          "BNcRdreALRFXTkOOUHK1EtK2wtaz5Ry4YfYCA_0QTpQtUbVlUls0VJXg7A8u-Ts1XbjhazAkj7I99e8QcYP7DkM",
        auth: "tBHItJI5svbpez7KI4CCXg",
      },
    }),
    unsubscribe: async () => true,
  };
  const env = {
    serviceWorker: {
      register: vi.fn(async () => ({
        pushManager: { getSubscription: async () => null, subscribe: async () => sub },
      })) as never,
    },
    permission: () => permission,
    requestPermission: vi.fn(async (): Promise<NotificationPermission> => (permission = "granted")),
  };
  return env;
}

describe("the push client over the mock orchestrator", () => {
  it("registers this browser, and the device is the one the person lists", async () => {
    await configure({ enabled: true });
    const env = browser();
    const out = await web.enablePush({ calls: client.api as never, env });
    expect(out.ok).toBe(true);
    const listed = await client.api.listMyDevices({});
    expect(listed.data?.devices).toHaveLength(1);
    expect(listed.data?.devices[0]).toMatchObject({
      channel: "webpush",
      platform: "web",
      label: "This browser",
    });
    expect(JSON.stringify(listed.data)).not.toContain("push.example.test");
    expect(out.ok && listed.data?.devices[0]?.id).toBe(out.ok ? out.deviceId : "");
  });

  it("is told, in words, that a deployment without push offers nothing", async () => {
    await configure({ enabled: false });
    const env = browser();
    expect(await web.enablePush({ calls: client.api as never, env })).toEqual({
      ok: false,
      reason: "not-offered",
    });
    expect(env.requestPermission).not.toHaveBeenCalled();
  });

  it("re-registers a device the orchestrator dropped, and removes it when turned off", async () => {
    await configure({ enabled: true });
    const env = browser();
    const first = await web.enablePush({ calls: client.api as never, env });
    expect(first.ok).toBe(true);
    // a second registration of the same address is the same device
    expect(await web.syncPush({ calls: client.api as never, env })).toBe("kept");
    await client.api.deleteDevice({ deviceId: first.ok ? first.deviceId : "" });
    expect(await web.syncPush({ calls: client.api as never, env })).toBe("registered");
    expect((await client.api.listMyDevices({})).data?.devices).toHaveLength(1);
  });

  it("sends a test push to the registered device", async () => {
    await configure({ enabled: true });
    const out = await web.enablePush({ calls: client.api as never, env: browser() });
    const { error } = await client.api.sendTestPush({ deviceId: out.ok ? out.deviceId : "" });
    expect(error).toBeUndefined();
  });
});
