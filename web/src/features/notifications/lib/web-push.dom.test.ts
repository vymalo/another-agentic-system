// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { storedDeviceId } from "./device";
import {
  digestOf,
  disablePush,
  enablePush,
  fromBase64Url,
  type PushCalls,
  type PushEnv,
  syncPush,
} from "./web-push";

// 65 octets of a made-up P-256 point, as the mock serves it (test-only)
const KEY =
  "BEl62iUYgUivxIkv69yViEuiBIa-Ib9-SkvMeAtA3LFgDzkrxZJjSgSnfckjBJuBkr3qBUYIHBQFLXYp5Nksh8U";
const ENDPOINT = "https://push.example.test/send/abc";

function sub(endpoint = ENDPOINT, key = fromBase64Url(KEY)) {
  return {
    endpoint,
    options: { applicationServerKey: key.buffer },
    toJSON: () => ({ endpoint, keys: { p256dh: "p", auth: "a" } }),
    unsubscribe: vi.fn(async () => true),
  };
}

function setup(
  over: { permission?: NotificationPermission; held?: ReturnType<typeof sub> | null } = {},
) {
  let permission = over.permission ?? "default";
  const asked = vi.fn(async (): Promise<NotificationPermission> => (permission = "granted"));
  let held = over.held ?? null;
  const made = sub();
  const manager = {
    getSubscription: vi.fn(async () => held),
    subscribe: vi.fn(async (_options?: unknown) => (held = made)),
  };
  const register = vi.fn(
    async () => ({ pushManager: manager }) as unknown as ServiceWorkerRegistration,
  );
  const env: PushEnv = {
    serviceWorker: { register },
    permission: () => permission,
    requestPermission: asked,
  };
  let seq = 0;
  const devices: { id: string }[] = [];
  const calls: PushCalls = {
    getConfig: vi.fn(async () => ({
      data: { notifications: { channels: ["webpush"], vapidPublicKey: KEY } },
      response: { status: 200 },
    })),
    registerDevice: vi.fn(async () => {
      const id = `dev-${++seq}`;
      devices.push({ id });
      return { data: { id }, response: { status: 200 } };
    }),
    deleteDevice: vi.fn(async ({ deviceId }) => {
      const at = devices.findIndex((d) => d.id === deviceId);
      if (at >= 0) devices.splice(at, 1);
      return { data: {}, response: { status: 200 } };
    }),
    listMyDevices: vi.fn(async () => ({
      data: { devices: [...devices] },
      response: { status: 200 },
    })),
  };
  return {
    env,
    calls,
    manager,
    register,
    asked,
    devices,
    held: () => held,
    setPermission: (p: NotificationPermission) => (permission = p),
  };
}

beforeEach(() => localStorage.clear());
afterEach(() => localStorage.clear());

describe("turning push on", () => {
  it("asks the browser, subscribes with the deployment's key and registers the device", async () => {
    const t = setup();
    const out = await enablePush({ calls: t.calls, env: t.env });
    expect(out).toEqual({ ok: true, deviceId: "dev-1" });
    expect(t.asked).toHaveBeenCalledTimes(1);
    expect(t.register).toHaveBeenCalledWith("/push-sw.js", { type: "module" });
    const asked = t.manager.subscribe.mock.calls[0]?.[0] as {
      userVisibleOnly: boolean;
      applicationServerKey: Uint8Array;
    };
    expect(asked.userVisibleOnly).toBe(true);
    expect(Array.from(asked.applicationServerKey)).toEqual(Array.from(fromBase64Url(KEY)));
    expect(t.calls.registerDevice).toHaveBeenCalledWith({
      body: {
        channel: "webpush",
        platform: "web",
        label: "This browser",
        subscription: { endpoint: ENDPOINT, keys: { p256dh: "p", auth: "a" } },
      },
    });
    expect(storedDeviceId()).toBe("dev-1");
  });

  it("keeps the endpoint out of the browser's storage", async () => {
    const t = setup();
    await enablePush({ calls: t.calls, env: t.env });
    expect(JSON.stringify({ ...localStorage })).not.toContain("push.example.test");
  });

  it("does not ask for a permission the deployment gives no use for", async () => {
    const t = setup();
    vi.mocked(t.calls.getConfig).mockResolvedValue({ data: {}, response: { status: 200 } });
    expect(await enablePush({ calls: t.calls, env: t.env })).toEqual({
      ok: false,
      reason: "not-offered",
    });
    expect(t.asked).not.toHaveBeenCalled();
  });

  it("keeps nothing when the person refuses", async () => {
    const t = setup({ permission: "denied" });
    expect(await enablePush({ calls: t.calls, env: t.env })).toEqual({
      ok: false,
      reason: "denied",
    });
    expect(t.calls.registerDevice).not.toHaveBeenCalled();
    expect(storedDeviceId()).toBeUndefined();
  });

  it("says a prompt that was closed is not a refusal", async () => {
    const t = setup();
    t.asked.mockResolvedValue("default");
    expect(await enablePush({ calls: t.calls, env: t.env })).toEqual({
      ok: false,
      reason: "dismissed",
    });
  });

  it("reports the orchestrator's refusal and remembers no device", async () => {
    const t = setup();
    vi.mocked(t.calls.registerDevice).mockResolvedValue({
      error: { detail: "too many devices" },
      response: { status: 409 },
    });
    const out = await enablePush({ calls: t.calls, env: t.env });
    expect(out).toEqual({ ok: false, reason: "failed", detail: "too many devices" });
    expect(storedDeviceId()).toBeUndefined();
  });
});

describe("keeping the registration true (pushsubscriptionchange)", () => {
  it("does nothing, and asks nothing, for a browser that never registered", async () => {
    const t = setup({ permission: "granted" });
    expect(await syncPush({ calls: t.calls, env: t.env })).toBe("idle");
    expect(t.calls.getConfig).not.toHaveBeenCalled();
  });

  it("leaves an unchanged subscription alone", async () => {
    const t = setup();
    await enablePush({ calls: t.calls, env: t.env });
    vi.mocked(t.calls.registerDevice).mockClear();
    expect(await syncPush({ calls: t.calls, env: t.env })).toBe("kept");
    expect(t.calls.registerDevice).not.toHaveBeenCalled();
  });

  it("registers a new endpoint as a new device and deletes the old one", async () => {
    const t = setup();
    await enablePush({ calls: t.calls, env: t.env });
    // the browser rotated the subscription behind the page's back
    const rotated = sub("https://push.example.test/send/rotated");
    t.manager.getSubscription.mockResolvedValue(rotated);
    expect(await syncPush({ calls: t.calls, env: t.env })).toBe("registered");
    expect(storedDeviceId()).toBe("dev-2");
    expect(t.calls.deleteDevice).toHaveBeenCalledWith({ deviceId: "dev-1" });
    expect(t.devices.map((d) => d.id)).toEqual(["dev-2"]);
  });

  it("subscribes again when the browser dropped the subscription", async () => {
    const t = setup();
    await enablePush({ calls: t.calls, env: t.env });
    t.manager.getSubscription.mockResolvedValue(null);
    t.manager.subscribe.mockClear();
    await syncPush({ calls: t.calls, env: t.env });
    expect(t.manager.subscribe).toHaveBeenCalledTimes(1);
  });

  it("registers again a device the orchestrator no longer lists", async () => {
    const t = setup();
    await enablePush({ calls: t.calls, env: t.env });
    t.devices.length = 0; // dropped after a 410
    expect(await syncPush({ calls: t.calls, env: t.env })).toBe("registered");
    expect(storedDeviceId()).toBe("dev-2");
  });

  it("drops a subscription made under another key", async () => {
    const stale = sub(ENDPOINT, new Uint8Array([9, 9, 9]));
    const t = setup({ permission: "granted", held: stale });
    localStorage.setItem("vymalo.push.device", "dev-0");
    t.devices.push({ id: "dev-0" });
    await syncPush({ calls: t.calls, env: t.env });
    expect(stale.unsubscribe).toHaveBeenCalled();
    expect(t.manager.subscribe).toHaveBeenCalled();
  });
});

describe("turning push off", () => {
  it("withdraws consent at the orchestrator, drops the subscription and forgets the device", async () => {
    const t = setup();
    await enablePush({ calls: t.calls, env: t.env });
    const registration = { pushManager: t.manager };
    Object.defineProperty(navigator, "serviceWorker", {
      configurable: true,
      value: { getRegistration: async () => registration },
    });
    expect(await disablePush({ calls: t.calls, env: t.env })).toBe(true);
    expect(t.calls.deleteDevice).toHaveBeenCalledWith({ deviceId: "dev-1" });
    expect(t.held()?.unsubscribe).toHaveBeenCalled();
    expect(storedDeviceId()).toBeUndefined();
  });

  it("keeps the device when the orchestrator could not delete it", async () => {
    const t = setup();
    await enablePush({ calls: t.calls, env: t.env });
    vi.mocked(t.calls.deleteDevice).mockResolvedValue({ error: {}, response: { status: 503 } });
    expect(await disablePush({ calls: t.calls, env: t.env })).toBe(false);
    expect(storedDeviceId()).toBe("dev-1");
  });

  it("keeps the device and the subscription when the delete could not be sent", async () => {
    const t = setup();
    await enablePush({ calls: t.calls, env: t.env });
    vi.mocked(t.calls.deleteDevice).mockRejectedValue(new TypeError("Failed to fetch"));
    Object.defineProperty(navigator, "serviceWorker", {
      configurable: true,
      value: { getRegistration: async () => ({ pushManager: t.manager }) },
    });
    expect(await disablePush({ calls: t.calls, env: t.env })).toBe(false);
    expect(t.held()?.unsubscribe).not.toHaveBeenCalled();
    expect(storedDeviceId()).toBe("dev-1");
  });
});

describe("the helpers", () => {
  it("reads base64url", () => {
    expect(Array.from(fromBase64Url("AQID"))).toEqual([1, 2, 3]);
    expect(Array.from(fromBase64Url("-_8"))).toEqual([251, 255]);
  });
  it("digests an endpoint to hex that is not the endpoint", async () => {
    const d = await digestOf(ENDPOINT);
    expect(d).toMatch(/^[0-9a-f]{64}$/);
    expect(d).not.toContain("push");
  });
});
