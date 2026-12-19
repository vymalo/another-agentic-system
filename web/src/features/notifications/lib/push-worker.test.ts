import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
// the worker is a plain module in `public/`: it is served as it is, and tested as it is
// @ts-expect-error a JavaScript file with no declarations
import * as worker from "../../../../public/push-sw.js";

/*
 * The service worker (ADR 0077): what it draws from a push, and what it refuses to. The payload is untrusted: nothing of
 * it reaches the notification but a closed kind, a count and a checked thread id.
 */
const {
  TITLES,
  readPayload,
  notificationOf,
  onPush,
  onClick,
  onSubscriptionChange,
  SUBSCRIPTION_CHANGED,
} = worker;

const text = (o: unknown) => JSON.stringify(o);
const THREAD = "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";

function registration(existing: { data?: { id: string } }[] = []) {
  const shown: [string, Record<string, unknown>][] = [];
  return {
    shown,
    getNotifications: vi.fn(async () => existing),
    showNotification: vi.fn(async (title: string, options: Record<string, unknown>) => {
      shown.push([title, options]);
    }),
    pushManager: { subscribe: vi.fn(async () => ({ endpoint: "x" })) },
  };
}
const push = (data: string | null) => ({ data: data === null ? null : { text: () => data } });

describe("what a push says", () => {
  it("reads a payload of the contract", () => {
    expect(
      readPayload(text({ v: 1, id: "n-1", kind: "needs_you", thread: THREAD, count: 2 })),
    ).toEqual({ id: "n-1", kind: "needs_you", thread: THREAD, count: 2 });
  });

  it.each([
    ["not JSON", "<script>alert(1)</script>"],
    ["an array", "[1]"],
    ["another version", text({ v: 2, kind: "needs_you" })],
    ["no version", text({ kind: "needs_you" })],
  ])("reads %s as nothing", (_, body) => {
    expect(readPayload(body)).toEqual({ id: null, kind: null, thread: null, count: null });
  });

  it("drops a member that is not what the contract says", () => {
    const got = readPayload(
      text({
        v: 1,
        id: "<img src=x onerror=1>",
        kind: "<b>needs_you</b>",
        thread: "../../evil?x=1",
        count: -3,
      }),
    );
    expect(got).toEqual({ id: null, kind: null, thread: null, count: null });
  });

  it("caps the count and refuses a fraction", () => {
    expect(readPayload(text({ v: 1, count: 5_000_000 })).count).toBe(999);
    expect(readPayload(text({ v: 1, count: 1.5 })).count).toBeNull();
  });
});

describe("the notification of a payload", () => {
  it("says a fixed sentence of the kind and never a word of the payload", () => {
    const [title, options] = notificationOf(
      readPayload(
        text({
          v: 1,
          id: "n-1",
          kind: "needs_you",
          thread: THREAD,
          title: "<b>Secret plan</b>",
          body: "x",
        }),
      ),
    );
    expect(title).toBe("A thread needs you");
    expect(JSON.stringify([title, options])).not.toContain("Secret");
    expect(options.body).toBe("Open the app to see it.");
  });

  it("tags the thread and the class, so a newer push replaces the older", () => {
    const a = notificationOf(readPayload(text({ v: 1, kind: "needs_you", thread: THREAD })));
    const b = notificationOf(readPayload(text({ v: 1, kind: "checkpoint", thread: THREAD })));
    const c = notificationOf(readPayload(text({ v: 1, kind: "done", thread: THREAD })));
    expect(a[1].tag).toBe(`${THREAD}:needs_you`);
    expect(b[1].tag).toBe(a[1].tag);
    expect(c[1].tag).toBe(`${THREAD}:done`);
  });

  it("shows an idle team with its own text, under the tag of the waits", () => {
    const [title, options] = notificationOf(
      readPayload(text({ v: 1, kind: "idle", thread: THREAD })),
    );
    expect(title).toBe("A team is idle");
    expect(options.tag).toBe(`${THREAD}:needs_you`);
  });

  it("opens the thread, or the app when it names none", () => {
    expect(
      notificationOf(readPayload(text({ v: 1, kind: "done", thread: THREAD })))[1].data.url,
    ).toBe(`/threads/${THREAD}`);
    expect(notificationOf(readPayload(text({ v: 1, kind: "test" })))[1].data.url).toBe("/");
  });

  it("counts, and shows a kind it does not know as a generic text", () => {
    expect(
      notificationOf(readPayload(text({ v: 1, kind: "needs_you", count: 3 })))[1].body,
    ).toContain("3 updates");
    expect(notificationOf(readPayload(text({ v: 1, kind: "from_the_future" })))[0]).toBe(
      "Something changed in your threads",
    );
  });
});

describe("a push event", () => {
  it("always shows a notification, even for a payload it cannot read", async () => {
    for (const data of [
      null,
      "garbage",
      text({ v: 1, id: "a-1", kind: "failed", thread: THREAD }),
    ]) {
      const reg = registration();
      await onPush(push(data), reg);
      expect(reg.shown).toHaveLength(1);
    }
  });

  it("shows a push that arrives twice once, by its id", async () => {
    const body = text({ v: 1, id: "n-9", kind: "needs_you", thread: THREAD });
    const reg = registration([{ data: { id: "n-9" } }]);
    await onPush(push(body), reg);
    expect(reg.shown).toHaveLength(0);
    const other = registration([{ data: { id: "n-8" } }]);
    await onPush(push(body), other);
    expect(other.shown).toHaveLength(1);
  });

  it("never reads the thread's text from the payload as markup", async () => {
    const reg = registration();
    await onPush(push(text({ v: 1, kind: "needs_you", thread: `${THREAD}"><script>` })), reg);
    const [title, options] = reg.shown[0] ?? ["", {}];
    expect(`${title}${JSON.stringify(options)}`).not.toContain("<script>");
    expect((options.data as { url: string }).url).toBe("/");
  });
});

describe("a tap on a notification", () => {
  const notification = (url: unknown) => ({ close: vi.fn(), data: { url } });

  it("closes it and takes an open window to the thread", async () => {
    const win = { focus: vi.fn(async () => {}), navigate: vi.fn(async () => {}) };
    const clients = { matchAll: vi.fn(async () => [win]), openWindow: vi.fn() };
    const n = notification(`/threads/${THREAD}`);
    await onClick(n, clients);
    expect(n.close).toHaveBeenCalled();
    expect(win.focus).toHaveBeenCalled();
    expect(win.navigate).toHaveBeenCalledWith(`/threads/${THREAD}`);
    expect(clients.openWindow).not.toHaveBeenCalled();
  });

  it("opens a window when none is open", async () => {
    const clients = { matchAll: vi.fn(async () => []), openWindow: vi.fn(async () => {}) };
    await onClick(notification(`/threads/${THREAD}`), clients);
    expect(clients.openWindow).toHaveBeenCalledWith(`/threads/${THREAD}`);
  });

  it("opens a new window when the open one cannot be taken over", async () => {
    const win = {
      focus: vi.fn(async () => {}),
      navigate: vi.fn(async () => Promise.reject(new Error("no"))),
    };
    const clients = { matchAll: vi.fn(async () => [win]), openWindow: vi.fn(async () => {}) };
    await onClick(notification("/"), clients);
    expect(clients.openWindow).toHaveBeenCalledWith("/");
  });

  it.each(["https://evil.example/", "//evil.example", "javascript:alert(1)", "/threads/../x", 7])(
    "never opens an address that is not a thread of this app: %s",
    async (url) => {
      const clients = { matchAll: vi.fn(async () => []), openWindow: vi.fn(async () => {}) };
      await onClick(notification(url), clients);
      expect(clients.openWindow).toHaveBeenCalledWith("/");
    },
  );
});

describe("pushsubscriptionchange", () => {
  const windows = () => {
    const w = { postMessage: vi.fn() };
    return { w, clients: { matchAll: vi.fn(async () => [w]) } };
  };

  it("tells the windows, which register the new address", async () => {
    const { w, clients } = windows();
    const reg = registration();
    await onSubscriptionChange({ newSubscription: { endpoint: "e" } }, reg, clients);
    expect(w.postMessage).toHaveBeenCalledWith({ type: SUBSCRIPTION_CHANGED, resubscribed: true });
    expect(reg.pushManager.subscribe).not.toHaveBeenCalled();
  });

  it("subscribes again with the old key when the browser gave none", async () => {
    const { w, clients } = windows();
    const reg = registration();
    const key = new Uint8Array([1, 2, 3]).buffer;
    await onSubscriptionChange(
      { newSubscription: null, oldSubscription: { options: { applicationServerKey: key } } },
      reg,
      clients,
    );
    expect(reg.pushManager.subscribe).toHaveBeenCalledWith({
      userVisibleOnly: true,
      applicationServerKey: key,
    });
    expect(w.postMessage).toHaveBeenCalledWith({ type: SUBSCRIPTION_CHANGED, resubscribed: true });
  });

  it("says so when it could not subscribe again", async () => {
    const { w, clients } = windows();
    const reg = registration();
    reg.pushManager.subscribe = vi.fn(async () => Promise.reject(new Error("denied")));
    await onSubscriptionChange(
      { oldSubscription: { options: { applicationServerKey: new ArrayBuffer(1) } } },
      reg,
      clients,
    );
    expect(w.postMessage).toHaveBeenCalledWith({ type: SUBSCRIPTION_CHANGED, resubscribed: false });
  });
});

describe("the titles of the contract", () => {
  it("are the ones docs/api/notifications-v1/kinds.md gives to Android and ntfy", () => {
    const page = readFileSync(
      new URL("../../../../../docs/api/notifications-v1/kinds.md", import.meta.url),
      "utf8",
    );
    const rows = [...page.matchAll(/^\| `(\w+)` \| (?:`\w+`|none) \| ([^|]+) \|/gm)];
    const documented = Object.fromEntries(rows.map((m) => [m[1], (m[2] ?? "").trim()]));
    expect(documented).toEqual(TITLES);
  });
});
