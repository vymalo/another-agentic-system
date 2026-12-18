/*
 * The service worker of the web's push notifications (ADR 0077, docs/api/notifications-v1.md).
 *
 * A push tells the person that a thread waits for them or ended. It never carries what the thread says, and this worker
 * adds nothing of its own: the title is a fixed sentence of the push's `kind`, the body a count, and nothing of the
 * payload is drawn but a closed `kind`, a positive count and a thread id that is checked against a strict shape. The
 * payload is untrusted: a notification takes plain text only, and a value that is not what the contract says is
 * dropped, not shown. A push is always answered with a notification (`userVisibleOnly`), a generic one when it cannot
 * be read.
 *
 * The worker is an ES module (`type: "module"`), so the tests import the functions below. It installs its listeners only
 * inside a service worker's own scope.
 */

/** The class of each `kind` the contract names; a kind that is not here is unknown, and shown generically. */
export const CLASS_OF = {
  needs_you: "needs_you",
  checkpoint: "needs_you",
  over_limit: "needs_you",
  idle: "needs_you",
  done: "done",
  pull_request: "done",
  failed: "done",
  cancelled: "done",
};

/** The fixed text of each kind (English, the only language of the contract today). Never a word of a thread. */
export const TITLES = {
  needs_you: "A thread needs you",
  checkpoint: "A team checkpoint needs you",
  over_limit: "A thread is paused at your limit",
  idle: "A team is idle",
  done: "A thread is done",
  pull_request: "A thread opened a pull request",
  failed: "A thread failed",
  cancelled: "A thread was stopped",
  test: "Test notification",
};
export const GENERIC_TITLE = "Something changed in your threads";
const TEST_BODY = "Notifications work on this device.";
const OPEN_BODY = "Open the app to see it.";

const THREAD_ID = /^[A-Za-z0-9-]{1,64}$/;
const NOTIFICATION_ID = /^[A-Za-z0-9._:-]{1,128}$/;
const MAX_COUNT = 999;

const isRecord = (v) => typeof v === "object" && v !== null && !Array.isArray(v);

/**
 * What a push says, read defensively. Always an object: `kind` is a known kind or null, `thread` a checked id or null,
 * `count` a whole number from 1 to 999 or null, `id` a checked id or null. Anything else in the payload is ignored.
 */
export function readPayload(text) {
  const out = { id: null, kind: null, thread: null, count: null };
  let value;
  try {
    value = JSON.parse(text);
  } catch {
    return out;
  }
  if (!isRecord(value) || value.v !== 1) return out;
  if (typeof value.id === "string" && NOTIFICATION_ID.test(value.id)) out.id = value.id;
  if (typeof value.kind === "string" && (value.kind === "test" || value.kind in CLASS_OF)) {
    out.kind = value.kind;
  }
  if (typeof value.thread === "string" && THREAD_ID.test(value.thread)) out.thread = value.thread;
  if (Number.isInteger(value.count) && value.count >= 1) {
    out.count = Math.min(value.count, MAX_COUNT);
  }
  return out;
}

/** The address a tap opens: the thread when there is one, else the app. Never built from anything but a checked id. */
export const urlOf = (thread) => (thread ? `/threads/${thread}` : "/");

/**
 * The notification of a payload: `[title, options]` for `showNotification`. The tag is the thread and the class, so a
 * newer push of the same thread and class replaces the older one on the device.
 */
export function notificationOf(payload) {
  const { id, kind, thread, count } = payload;
  const title = kind ? TITLES[kind] : GENERIC_TITLE;
  const cls = kind ? (CLASS_OF[kind] ?? "test") : "other";
  let body = OPEN_BODY;
  if (kind === "test") body = TEST_BODY;
  else if (count && count > 1) body = `${count} updates. ${OPEN_BODY}`;
  const tag = thread ? `${thread}:${cls}` : `app:${cls}`;
  return [title, { body, tag, renotify: true, data: { id, kind, url: urlOf(thread) } }];
}

/** Whether a notification of this id is already shown: a push may arrive twice (the contract's recipe, point 4). */
async function shown(registration, tag, id) {
  if (!id) return false;
  const list = await registration.getNotifications({ tag });
  return list.some((n) => n.data && n.data.id === id);
}

/** A push arrived: show it, once. */
export async function onPush(event, registration) {
  let text = "";
  try {
    text = event.data ? event.data.text() : "";
  } catch {
    text = "";
  }
  const [title, options] = notificationOf(readPayload(text));
  if (await shown(registration, options.tag, options.data.id)) return;
  await registration.showNotification(title, options);
}

/** A notification was tapped: focus a window of the app and take it to the thread, else open one. */
export async function onClick(notification, clients) {
  notification.close();
  const raw =
    notification.data && typeof notification.data.url === "string" ? notification.data.url : "/";
  // only a path of this origin: the worker's own scope, never an address from a payload
  const url = /^\/(?:threads\/[A-Za-z0-9-]{1,64})?$/.test(raw) ? raw : "/";
  const windows = await clients.matchAll({ type: "window", includeUncontrolled: true });
  const mine = windows[0];
  if (mine) {
    try {
      await mine.focus();
      if (typeof mine.navigate === "function") await mine.navigate(url);
      return;
    } catch {
      // fall through to a new window
    }
  }
  await clients.openWindow(url);
}

/** The message the worker posts to the app's windows when the browser changed the subscription. */
export const SUBSCRIPTION_CHANGED = "vymalo.push-subscription-changed";

/**
 * The browser rotated or dropped the subscription (`pushsubscriptionchange`). Subscribe again with the same key when it
 * did not do so itself, then tell the windows: the page registers the new address (the worker holds no session), and
 * a page that opens later finds the change by itself (`syncPush`).
 */
export async function onSubscriptionChange(event, registration, clients) {
  let subscription = event.newSubscription ?? null;
  if (!subscription) {
    const key = event.oldSubscription?.options?.applicationServerKey;
    if (key) {
      try {
        subscription = await registration.pushManager.subscribe({
          userVisibleOnly: true,
          applicationServerKey: key,
        });
      } catch {
        subscription = null;
      }
    }
  }
  const windows = await clients.matchAll({ type: "window", includeUncontrolled: true });
  for (const w of windows)
    w.postMessage({ type: SUBSCRIPTION_CHANGED, resubscribed: subscription !== null });
}

/** Wire the listeners; only in a service worker's scope. */
export function install(scope) {
  scope.addEventListener("push", (event) => event.waitUntil(onPush(event, scope.registration)));
  scope.addEventListener("notificationclick", (event) =>
    event.waitUntil(onClick(event.notification, scope.clients)),
  );
  scope.addEventListener("pushsubscriptionchange", (event) =>
    event.waitUntil(onSubscriptionChange(event, scope.registration, scope.clients)),
  );
  scope.addEventListener("install", () => scope.skipWaiting());
  scope.addEventListener("activate", (event) => event.waitUntil(scope.clients.claim()));
}

if (typeof ServiceWorkerGlobalScope !== "undefined" && self instanceof ServiceWorkerGlobalScope) {
  install(self);
}
