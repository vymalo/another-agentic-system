import { api } from "@/lib/api/client";
import { forgetDevice, rememberDevice, storedDeviceId, storedDigest } from "./device";

/*
 * This browser as a Web Push device (ADR 0077, docs/api/notifications-v1.md, "The client recipe"): register the
 * service worker, read the VAPID public key from `getConfig`, subscribe with `userVisibleOnly`, register the device
 * (`registerDevice`), and keep the registration true (`syncPush`). The orchestrator has no way to rename a device or to
 * rotate its subscription (`PATCH` is not built), so a changed subscription is a new device and a delete of the old one.
 */

export const WORKER_URL = "/push-sw.js";
/** What the worker (`public/push-sw.js`) posts to the page when the browser changed the subscription. */
export const SUBSCRIPTION_CHANGED = "vymalo.push-subscription-changed";
export const DEVICE_LABEL = "This browser";

type Result<T> = Promise<{
  data?: T;
  error?: unknown;
  response: { status: number };
}>;

/** What this file needs of the chat API: the calls it makes, so a test can hand it fakes. */
export type PushCalls = {
  getConfig(args: Record<string, never>): Result<{
    notifications?: { channels: string[]; vapidPublicKey?: string } | undefined;
  }>;
  registerDevice(args: {
    body: {
      channel: "webpush";
      platform: "web";
      label: string;
      subscription: { endpoint: string; keys: { p256dh: string; auth: string } };
    };
  }): Result<{ id: string }>;
  deleteDevice(args: { deviceId: string }): Result<unknown>;
  listMyDevices(args: Record<string, never>): Result<{ devices: { id: string }[] }>;
};

/** The browser, as far as this file reads it. */
export type PushEnv = {
  serviceWorker: Pick<ServiceWorkerContainer, "register">;
  permission: () => NotificationPermission;
  requestPermission: () => Promise<NotificationPermission>;
};

export type PushDeps = { calls: PushCalls; env: PushEnv };

export const browserEnv = (): PushEnv => ({
  serviceWorker: navigator.serviceWorker,
  permission: () => Notification.permission,
  requestPermission: () => Notification.requestPermission(),
});

/** Whether this browser can do Web Push at all (a service worker, a push manager, notifications, a secure context). */
export function pushSupported(): boolean {
  return (
    typeof window !== "undefined" &&
    window.isSecureContext !== false &&
    "serviceWorker" in navigator &&
    "PushManager" in window &&
    "Notification" in window
  );
}

const defaults = (): PushDeps => ({ calls: api as unknown as PushCalls, env: browserEnv() });

/** A base64url string (the VAPID key, the keys of a subscription) as bytes. */
export function fromBase64Url(text: string): Uint8Array<ArrayBuffer> {
  const pad = "=".repeat((4 - (text.length % 4)) % 4);
  const bin = atob((text + pad).replace(/-/g, "+").replace(/_/g, "/"));
  const out = new Uint8Array(new ArrayBuffer(bin.length));
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

/** A digest of an endpoint, as hex: tells a changed subscription from an unchanged one, and is not the address. */
export async function digestOf(endpoint: string): Promise<string> {
  const bytes = new TextEncoder().encode(endpoint);
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return Array.from(hash, (b) => b.toString(16).padStart(2, "0")).join("");
}

export type Reason =
  /** The deployment sends no push (`getConfig` has no `notifications`, or no key, or no `webpush`). */
  | "not-offered"
  /** The person said no, or the browser blocks notifications: only the browser's own settings change that. */
  | "denied"
  /** The person closed the permission prompt. */
  | "dismissed"
  | "failed";

export type Outcome =
  | { ok: true; deviceId: string }
  | { ok: false; reason: Reason; detail?: string };

/** The VAPID key of the deployment, or null when it sends no Web Push. */
export async function vapidKey({ calls }: PushDeps = defaults()): Promise<string | null> {
  const { data } = await calls.getConfig({});
  const n = data?.notifications;
  return n?.vapidPublicKey && n.channels.includes("webpush") ? n.vapidPublicKey : null;
}

const same = (a: ArrayBuffer | null | undefined, b: Uint8Array) =>
  !!a && new Uint8Array(a).length === b.length && new Uint8Array(a).every((v, i) => v === b[i]);

/** The subscription of the worker's registration for `key`: the one it holds, or a new one when it holds none or another key's. */
async function subscription(
  registration: ServiceWorkerRegistration,
  key: Uint8Array<ArrayBuffer>,
): Promise<PushSubscription> {
  const held = await registration.pushManager.getSubscription();
  if (held && same(held.options.applicationServerKey, key)) return held;
  // the deployment's key changed (the VAPID key was replaced): the old subscription would be refused
  await held?.unsubscribe();
  return registration.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: key });
}

async function register(
  calls: PushCalls,
  sub: PushSubscription,
): Promise<{ id: string; digest: string } | { status: number; detail?: string }> {
  const json = sub.toJSON();
  const p256dh = json.keys?.p256dh;
  const auth = json.keys?.auth;
  if (!json.endpoint || !p256dh || !auth)
    return { status: 0, detail: "The subscription has no keys." };
  const done = await calls.registerDevice({
    body: {
      channel: "webpush",
      platform: "web",
      label: DEVICE_LABEL,
      subscription: { endpoint: json.endpoint, keys: { p256dh, auth } },
    },
  });
  if (!done.data) {
    const e = done.error as { detail?: string } | undefined;
    return { status: done.response.status, ...(e?.detail ? { detail: e.detail } : {}) };
  }
  return { id: done.data.id, digest: await digestOf(json.endpoint) };
}

/**
 * Turn push on for this browser. Called from a person's click, because that is what lets the browser show its permission
 * prompt. Asks for the permission, subscribes, registers the device and remembers it.
 */
export async function enablePush(deps: PushDeps = defaults()): Promise<Outcome> {
  const { calls, env } = deps;
  try {
    const key = await vapidKey(deps);
    if (!key) return { ok: false, reason: "not-offered" };
    const permission =
      env.permission() === "default" ? await env.requestPermission() : env.permission();
    if (permission === "denied") return { ok: false, reason: "denied" };
    if (permission !== "granted") return { ok: false, reason: "dismissed" };
    const registration = await env.serviceWorker.register(WORKER_URL, { type: "module" });
    const sub = await subscription(registration, fromBase64Url(key));
    const made = await register(calls, sub);
    if (!("id" in made)) {
      return { ok: false, reason: "failed", ...(made.detail ? { detail: made.detail } : {}) };
    }
    const previous = storedDeviceId();
    rememberDevice(made.id, made.digest);
    // the same address again is the same device; another id means the old one is stale
    if (previous && previous !== made.id) await calls.deleteDevice({ deviceId: previous });
    return { ok: true, deviceId: made.id };
  } catch (e) {
    return { ok: false, reason: "failed", detail: e instanceof Error ? e.message : String(e) };
  }
}

/** Turn push off for this browser: withdraw consent at the orchestrator, then drop the subscription. */
export async function disablePush(deps: PushDeps = defaults()): Promise<boolean> {
  const id = storedDeviceId();
  if (id) {
    // a call that cannot be made at all throws (`rpc.ts`): the device is not deleted
    const gone = await deps.calls.deleteDevice({ deviceId: id }).catch(() => undefined);
    // a device that is not there already is as good as deleted
    if (!gone || (gone.error && gone.response.status !== 404)) return false;
  }
  try {
    const registration = await navigator.serviceWorker.getRegistration(WORKER_URL);
    await (await registration?.pushManager.getSubscription())?.unsubscribe();
  } catch {
    // the registration is gone with the page's own storage: nothing is left to drop
  }
  forgetDevice();
  return true;
}

/**
 * Keep this device's registration true. Run when the app opens and when the worker says the browser changed the
 * subscription. Does nothing for a browser that was never registered, never asks for a permission, and never shows
 * anything: it re-registers a subscription whose endpoint changed (`pushsubscriptionchange`), a device the orchestrator
 * no longer lists (it was dropped after a `410`), and a subscription made under another VAPID key.
 */
export async function syncPush(
  deps: PushDeps = defaults(),
): Promise<"idle" | "kept" | "registered" | "failed"> {
  const { calls, env } = deps;
  const id = storedDeviceId();
  if (!id || env.permission() !== "granted") return "idle";
  try {
    const key = await vapidKey(deps);
    if (!key) return "idle";
    const registration = await env.serviceWorker.register(WORKER_URL, { type: "module" });
    const sub = await subscription(registration, fromBase64Url(key));
    const endpoint = sub.endpoint;
    const listed = await calls.listMyDevices({});
    const known = !!listed.data?.devices.some((d) => d.id === id);
    if (known && storedDigest() === (await digestOf(endpoint))) return "kept";
    const made = await register(calls, sub);
    if (!("id" in made)) return "failed";
    rememberDevice(made.id, made.digest);
    if (made.id !== id) await calls.deleteDevice({ deviceId: id });
    return "registered";
  } catch {
    return "failed";
  }
}
