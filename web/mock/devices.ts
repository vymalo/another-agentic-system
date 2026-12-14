/**
 * The mock's push devices (ADR 0077, slice N3b): `listMyDevices`, `registerDevice` and `deleteDevice`, and the
 * `notifications` member of `getConfig`. Each answer has the type `orchestrator/schema/chat/devices.cstack` gives its
 * procedure, and `server.contract.test.ts` validates every one against it.
 *
 * It is a function of its state and the request, with no I/O of its own (`server.ts` reads the body and writes the
 * answer). What it checks is what the orchestrator checks, in the same order
 * (`orchestrator/crates/api/src/devices.rs`, `orchestrator/crates/app/src/app/devices.rs`): the permission, the
 * deployment, the channel, the endpoint, the label, the limit. **An address is read to be checked and never kept or
 * echoed**: the mock holds a one-way digest of it for "the same address again", as the orchestrator's store does.
 */
import { createHash } from "node:crypto";
import type { components } from "./schema-types";
import type { Reply } from "./user-tools";

export type DeviceView = components["schemas"]["DeviceView"];
export type NotificationSettings = components["schemas"]["NotificationSettings"];

/** The levels of a person, and a thread's own as well as `inherit` (ADR 0077, slice N3d). */
const LEVELS = ["all", "needs_you", "off"] as const;
/** The languages the fixed text of a push exists in; the first is the default. */
export const LANGUAGES = ["en"] as const;
/** A burst of test pushes, as the orchestrator limits them (five, then one every 12 seconds; here the burst only). */
export const TEST_PUSH_BURST = 5;

/** The most devices a person has: the eleventh is a 409. */
export const MAX_DEVICES = 10;

/** A VAPID public key for the mock: 65 octets of an uncompressed P-256 point, as base64url (made up, test-only). */
export const MOCK_VAPID_PUBLIC_KEY =
  "BEl62iUYgUivxIkv69yViEuiBIa-Ib9-SkvMeAtA3LFgDzkrxZJjSgSnfckjBJuBkr3qBUYIHBQFLXYp5Nksh8U";

const CHANNELS = ["webpush", "unifiedpush"] as const;
const ALL_CHANNELS = ["webpush", "unifiedpush", "ntfy", "apns"];
const PLATFORMS = ["web", "android", "ios", "desktop"];

/** What a test sets for its session (`POST /__mock/devices`). */
export type DevicesConfig = {
  /** False: the deployment sends no push: every procedure is a 404 `notifications_disabled`, and `getConfig` says nothing. */
  enabled: boolean;
  /** True: the secret store is down, so a registration is a 503 and keeps nothing. */
  sealDown: boolean;
  /** What the push service answers a test push with: accepted (the default), gone, refuses or busy. */
  service: "accepts" | "gone" | "refuses" | "busy";
};

type Stored = {
  view: DeviceView;
  /** A digest of the address, for "the same address again"; never the address. */
  digest: string;
  /** Another person's device, which this person's calls never see. */
  foreign: boolean;
};

/** One session's devices. */
export type Devices = {
  config: DevicesConfig;
  items: Stored[];
  seq: number;
  /** The person's settings; `all` and `en` until they change them. */
  settings: NotificationSettings;
  /** The thread levels the person set; a thread not here is `inherit`. */
  threadLevels: Map<string, string>;
  /** Test pushes sent, by device id, in order: what a test reads back. Holds no address. */
  tests: string[];
};

export const newDevices = (): Devices => ({
  config: { enabled: false, sealDown: false, service: "accepts" },
  items: [],
  seq: 0,
  settings: { level: "all", language: "en" },
  threadLevels: new Map(),
  tests: [],
});

const problem = (status: number, title: string, detail: string, code?: string): Reply => ({
  status,
  type: "application/problem+json",
  body: { title, status, detail, ...(code ? { code } : {}) },
  ...(status === 503 ? { headers: { "retry-after": "5" } } : {}),
});

const OFF = problem(
  404,
  "Not found",
  "notifications are not enabled on this deployment",
  "notifications_disabled",
);

/** What a test may set (`POST /__mock/devices`); a refusal says what was wrong. */
export function configure(devices: Devices, body: unknown): string | null {
  if (typeof body !== "object" || body === null || Array.isArray(body)) return "a JSON object";
  const set = body as Record<string, unknown>;
  for (const key of Object.keys(set)) {
    if (key !== "enabled" && key !== "sealDown" && key !== "foreignDevice" && key !== "service") {
      return `unknown member ${key}`;
    }
  }
  for (const key of ["enabled", "sealDown"] as const) {
    if (key in set) {
      if (typeof set[key] !== "boolean") return `${key} must be a boolean`;
      devices.config[key] = set[key];
    }
  }
  if ("service" in set) {
    if (!["accepts", "gone", "refuses", "busy"].includes(String(set.service))) {
      return "service must be accepts, gone, refuses or busy";
    }
    devices.config.service = set.service as DevicesConfig["service"];
  }
  if (set.foreignDevice === true) {
    devices.seq += 1;
    devices.items.push({
      view: {
        id: deviceId(devices.seq),
        channel: "webpush",
        platform: "web",
        label: "Somebody else's",
        createdAt: new Date().toISOString(),
      },
      digest: `foreign-${devices.seq}`,
      foreign: true,
    });
  }
  return null;
}

/** The `notifications` member of `getConfig`: absent when the deployment sends no push. */
export const notificationsConfig = (devices: Devices) =>
  devices.config.enabled
    ? { notifications: { channels: [...CHANNELS], vapidPublicKey: MOCK_VAPID_PUBLIC_KEY } }
    : {};

const deviceId = (n: number): string =>
  `0198c2d4-0000-7000-8000-${n.toString(16).padStart(12, "0")}`;

const isPublicHttps = (endpoint: string): boolean => {
  let url: URL;
  try {
    url = new URL(endpoint);
  } catch {
    return false;
  }
  if (url.protocol !== "https:" || url.username !== "" || url.password !== "") return false;
  const host = url.hostname.replace(/^\[|\]$/g, "");
  if (host === "localhost" || host.endsWith(".localhost")) return false;
  if (host.includes(":")) return false; // an IPv6 literal: refused, as the guard does for the loopback and private ranges
  const parts = host.split(".").map(Number);
  if (parts.length === 4 && parts.every((p) => Number.isInteger(p) && p >= 0 && p <= 255)) {
    const [a = 0, b = 0] = parts;
    const private_ =
      a === 0 ||
      a === 10 ||
      a === 127 ||
      (a === 169 && b === 254) ||
      (a === 172 && b >= 16 && b <= 31) ||
      (a === 192 && b === 168) ||
      (a === 100 && b >= 64 && b <= 127) ||
      a >= 224;
    return !private_;
  }
  return true;
};

const bad = (detail: string): Reply => problem(400, "Bad Request", detail);

/** `listMyDevices`. */
export function listMyDevices(devices: Devices, may: boolean): Reply {
  if (!may) return forbidden();
  if (!devices.config.enabled) return OFF;
  return {
    status: 200,
    body: { devices: devices.items.filter((d) => !d.foreign).map((d) => d.view) },
  };
}

const forbidden = (): Reply =>
  problem(403, "Forbidden", "the permission thread.read is needed", "forbidden");

/** `registerDevice`: the body is read and judged, never kept. */
export function registerDevice(devices: Devices, may: boolean, body: unknown): Reply {
  if (!may) return forbidden();
  if (!devices.config.enabled) return OFF;
  if (typeof body !== "object" || body === null || Array.isArray(body)) {
    return bad("the body must be a JSON object");
  }
  const set = body as Record<string, unknown>;
  const members = ["channel", "platform", "label", "subscription", "token"];
  if (Object.keys(set).some((k) => !members.includes(k))) {
    return bad("the body has a member this request does not take");
  }
  if (typeof set.channel !== "string" || !ALL_CHANNELS.includes(set.channel)) {
    return bad("`channel` is not one of webpush, unifiedpush, ntfy, apns");
  }
  if (typeof set.platform !== "string" || !PLATFORMS.includes(set.platform)) {
    return bad("`platform` is not one of web, android, ios, desktop");
  }
  if (typeof set.label !== "string") return bad("a member the body needs is missing");
  if (!(CHANNELS as readonly string[]).includes(set.channel)) {
    return problem(
      422,
      "Unprocessable Content",
      "this deployment takes no devices of that channel",
      "channel_unavailable",
    );
  }
  const sub = set.subscription;
  if (typeof sub !== "object" || sub === null || Array.isArray(sub)) {
    return bad("a member the body needs is missing");
  }
  const { endpoint, keys } = sub as { endpoint?: unknown; keys?: unknown };
  if (typeof endpoint !== "string" || typeof keys !== "object" || keys === null) {
    return bad("a member the body needs is missing");
  }
  const { p256dh, auth } = keys as { p256dh?: unknown; auth?: unknown };
  if (typeof p256dh !== "string" || typeof auth !== "string") {
    return bad("a member the body needs is missing");
  }
  if (!isPublicHttps(endpoint)) {
    return problem(
      422,
      "Unprocessable Content",
      "the endpoint must be an https address the egress guard allows",
      "invalid_endpoint",
    );
  }
  const label = [...set.label];
  if (label.length < 1 || label.length > 80 || /\p{Cc}/u.test(set.label)) {
    return bad("a label is 1 to 80 characters, none a control character");
  }
  const digest = createHash("sha256").update(`${set.channel}\0${endpoint}`).digest("hex");
  const held = devices.items.find((d) => !d.foreign && d.digest === digest);
  if (held) {
    held.view = {
      ...held.view,
      platform: set.platform as DeviceView["platform"],
      label: set.label,
    };
    return { status: 201, body: { id: held.view.id } };
  }
  if (devices.items.filter((d) => !d.foreign).length >= MAX_DEVICES) {
    return problem(
      409,
      "Conflict",
      `a person has at most ${MAX_DEVICES} devices`,
      "too_many_devices",
    );
  }
  if (devices.config.sealDown) {
    return problem(
      503,
      "Service Unavailable",
      "devices cannot be kept now",
      "notifications_unavailable",
    );
  }
  devices.seq += 1;
  const view: DeviceView = {
    id: deviceId(devices.seq),
    channel: set.channel as DeviceView["channel"],
    platform: set.platform as DeviceView["platform"],
    label: set.label,
    createdAt: new Date().toISOString(),
  };
  devices.items.push({ view, digest, foreign: false });
  return { status: 201, body: { id: view.id } };
}

/** `deleteDevice`: a device of another person, one that never was and an id that is not one are the same 404. */
export function deleteDevice(devices: Devices, may: boolean, id: string): Reply {
  if (!may) return forbidden();
  if (!devices.config.enabled) return OFF;
  const at = devices.items.findIndex((d) => !d.foreign && d.view.id === id);
  if (at < 0) return problem(404, "Not found", "not found");
  devices.items.splice(at, 1);
  return { status: 204 };
}

/** `getNotificationSettings`. */
export function getNotificationSettings(devices: Devices, may: boolean): Reply {
  if (!may) return forbidden();
  if (!devices.config.enabled) return OFF;
  return { status: 200, body: { ...devices.settings } };
}

/** `putNotificationSettings`: the level is judged first, then the language, as the orchestrator does. */
export function putNotificationSettings(devices: Devices, may: boolean, body: unknown): Reply {
  if (!may) return forbidden();
  if (!devices.config.enabled) return OFF;
  if (typeof body !== "object" || body === null || Array.isArray(body)) {
    return bad("the body must be a JSON object");
  }
  const set = body as Record<string, unknown>;
  if (Object.keys(set).some((k) => k !== "level" && k !== "language")) {
    return bad("the body has a member this request does not take");
  }
  if (typeof set.level !== "string") return bad("a member the body needs is missing");
  if (set.language !== undefined && set.language !== null && typeof set.language !== "string") {
    return bad("a member of the body is not text");
  }
  if (!(LEVELS as readonly string[]).includes(set.level)) {
    return problem(
      422,
      "Unprocessable Content",
      "the level is not one of all, needs_you, off",
      "invalid_level",
    );
  }
  const language = typeof set.language === "string" ? set.language : LANGUAGES[0];
  if (!(LANGUAGES as readonly string[]).includes(language)) {
    return problem(
      422,
      "Unprocessable Content",
      "the language is not one this deployment has text in",
      "invalid_language",
    );
  }
  devices.settings = { level: set.level as NotificationSettings["level"], language };
  return { status: 200, body: { ...devices.settings } };
}

/**
 * `getNotification`: the mock makes no notification, so every id is the same 404 the orchestrator answers for a
 * notification that is not the caller's, never was, or expired.
 */
export function getNotification(devices: Devices, may: boolean): Reply {
  if (!may) return forbidden();
  if (!devices.config.enabled) return OFF;
  return problem(404, "Not Found", "no such notification");
}

/** `getThreadNotifications`: the caller has checked that the thread is theirs. */
export function getThreadNotifications(devices: Devices, may: boolean, thread: string): Reply {
  if (!may) return forbidden();
  if (!devices.config.enabled) return OFF;
  return { status: 200, body: { level: devices.threadLevels.get(thread) ?? "inherit" } };
}

/** `putThreadNotifications`: `inherit` forgets the thread's own level. */
export function putThreadNotifications(
  devices: Devices,
  may: boolean,
  thread: string,
  body: unknown,
): Reply {
  if (!may) return forbidden();
  if (!devices.config.enabled) return OFF;
  if (typeof body !== "object" || body === null || Array.isArray(body)) {
    return bad("the body must be a JSON object");
  }
  const set = body as Record<string, unknown>;
  if (Object.keys(set).some((k) => k !== "level")) {
    return bad("the body has a member this request does not take");
  }
  if (typeof set.level !== "string") return bad("a member the body needs is missing");
  if (set.level === "inherit") devices.threadLevels.delete(thread);
  else if ((LEVELS as readonly string[]).includes(set.level)) {
    devices.threadLevels.set(thread, set.level);
  } else {
    return problem(
      422,
      "Unprocessable Content",
      "the level is not one of all, needs_you, off",
      "invalid_level",
    );
  }
  return { status: 200, body: { level: set.level } };
}

/**
 * `sendTestPush`: one push of kind `test` to the person's device, in one try. A device of another person, one that
 * never was and an id that is not one are the same 404. The burst is the orchestrator's: the sixth in a row is a 429.
 */
export function sendTestPush(devices: Devices, may: boolean, id: string): Reply {
  if (!may) return forbidden();
  // the limiter is in front of everything but the permission, as in `orchestrator/crates/api/src/devices.rs`
  if (devices.tests.length >= TEST_PUSH_BURST) {
    return problem(
      429,
      "Too Many Requests",
      "too many test pushes: try again shortly",
      "rate_limited",
    );
  }
  if (!devices.config.enabled) return OFF;
  const at = devices.items.findIndex((d) => !d.foreign && d.view.id === id);
  if (at < 0) return problem(404, "Not found", "not found");
  devices.tests.push(id);
  switch (devices.config.service) {
    case "gone":
      devices.items.splice(at, 1);
      return problem(
        409,
        "Conflict",
        "the push service says the device is gone; it was removed",
        "device_gone",
      );
    case "refuses":
      return problem(409, "Conflict", "the push service refused the push", "push_refused");
    case "busy":
      return {
        ...problem(503, "Service Unavailable", "the push service is busy", "push_unavailable"),
        headers: { "retry-after": "30" },
      };
    default: {
      const device = devices.items[at];
      if (device) device.view = { ...device.view, lastPushAt: new Date().toISOString() };
      return { status: 202, body: "" };
    }
  }
}
