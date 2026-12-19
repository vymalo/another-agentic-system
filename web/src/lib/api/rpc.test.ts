import { decode, encode } from "cborg";
import { afterEach, describe, expect, it, vi } from "vitest";
import { wireShapes } from "./generated/chat/src/models";
import { absent, chatClient, type Frame, problemOfBody, publicClient, RpcRefusal } from "./rpc";

/*
 * What the web puts around the generated RPC clients (ADR 0125): the calls it makes, how a refusal and a success read, and how
 * a `@stream` procedure is read, item by item as the bytes arrive.
 */

const ERROR_TAG = Uint8Array.of(0xd9, 0xbf, 0x04);
const json = (value: unknown, status = 200) =>
  new Response(JSON.stringify(value), { status, headers: { "content-type": "application/json" } });
const item = (value: unknown) => encode(value);
const refusal = (body: unknown) => Uint8Array.of(...ERROR_TAG, ...encode(body));

/** A request as the generated client made it: its URL, its method, its headers and its decoded body. */
async function seen(request: Request) {
  const text = await request.clone().text();
  return {
    method: request.method,
    path: new URL(request.url).pathname,
    accept: request.headers.get("accept"),
    body: text ? (JSON.parse(text) as unknown) : undefined,
  };
}

describe("a call", () => {
  it("is a POST of the arguments to /rpc/procedure.<name>, with the names the schema gives", async () => {
    const asked: unknown[] = [];
    const { calls } = chatClient(async (request) => {
      asked.push(await seen(request));
      return json({});
    }, "http://x");
    await calls.getThread({ threadId: "a/b" });
    await calls.patchThread({ threadId: "t", body: { title: "New" } });
    await calls.listThreads({ limit: 5, order: "rail" });
    expect(asked).toEqual([
      {
        method: "POST",
        path: "/rpc/procedure.getThread",
        accept: "application/json",
        body: { threadId: "a/b" },
      },
      {
        method: "POST",
        path: "/rpc/procedure.patchThread",
        accept: "application/json",
        body: { threadId: "t", body: { title: "New" } },
      },
      {
        method: "POST",
        path: "/rpc/procedure.listThreads",
        accept: "application/json",
        body: { limit: 5, order: "rail" },
      },
    ]);
  });

  it("goes to /public/rpc/ for the operations that need no sign-in", async () => {
    let asked: unknown;
    const { calls } = publicClient(async (request) => {
      asked = await seen(request);
      return json({ issuer: "https://issuer.example", clientId: "web", scope: "openid" });
    }, "http://x");
    const { data } = await calls.getPublicAuth({});
    expect(data).toEqual({ issuer: "https://issuer.example", clientId: "web", scope: "openid" });
    expect(asked).toMatchObject({ method: "POST", path: "/public/rpc/procedure.getPublicAuth" });
  });

  it("answers the data with the members that are null taken out, as the app has always read an absent one", async () => {
    const { calls } = chatClient(
      async () =>
        json({
          id: "t",
          owner: "a@example.com",
          title: "T",
          description: null,
          target: { agentId: "adam", release: null },
          state: "done",
          tools: null,
          job: null,
          createdAt: "2026-12-01T00:00:00Z",
          updatedAt: "2026-12-01T00:00:00Z",
          lastSeq: 3,
          pinned: null,
        }),
      "http://x",
    );
    const { data, response } = await calls.getThread({ threadId: "t" });
    expect(response).toMatchObject({ ok: true, status: 200 });
    expect(data).toBeDefined();
    expect(Object.keys(data ?? {}).sort()).toEqual(
      ["createdAt", "id", "lastSeq", "owner", "state", "target", "title", "updatedAt"].sort(),
    );
    expect(data?.target).toEqual({ agentId: "adam" });
  });

  it("leaves a null that is an answer: the usage's currency and prices, a line's price", async () => {
    const { calls } = chatClient(
      async () =>
        json({
          month: "2026-12",
          currency: null,
          prices: null,
          tasks: 1,
          models: [{ model: "m", provider: "p", price: null, inputTokens: 1, outputTokens: 1 }],
          sandbox: [],
          clients: [],
          unmeasured: { tasks: 0 },
          total: { amount: "0", complete: true, unpriced: { models: [], sandbox: [] } },
        }),
      "http://x",
    );
    const { data } = await calls.getMyUsage({ month: "2026-12" });
    expect(data?.currency).toBeNull();
    expect(data?.prices).toBeNull();
  });

  it("keeps the nulls of a free-form member: they are values there", () => {
    const page = {
      threadId: "t",
      start: 1,
      end: 2,
      head: 2,
      earlier: false,
      projection: 1,
      anchor: null,
      frames: [{ id: 2, event: { type: "STATE_SNAPSHOT", snapshot: { job: null, thread: null } } }],
    };
    expect(absent(page, "HistoryPage", wireShapes)).toEqual({
      ...page,
      anchor: undefined,
      frames: page.frames,
    });
    expect(Object.hasOwn(absent(page, "HistoryPage", wireShapes) as object, "anchor")).toBe(false);
  });

  it("reads a refusal as the problem it was: the old code leads the message, and the status is the answer's", async () => {
    const { calls } = chatClient(
      async () => json({ code: "conflict", message: "thread_active: the thread is working" }, 409),
      "http://x",
    );
    const { data, error, response } = await calls.deleteThread({ threadId: "t" });
    expect(data).toBeUndefined();
    expect(response).toMatchObject({ ok: false, status: 409 });
    expect(error).toEqual({
      status: 409,
      code: "thread_active",
      detail: "the thread is working",
      rpcCode: "conflict",
    });
  });

  it("reads the code of a 403 from its details", () => {
    expect(
      problemOfBody(
        {
          code: "permission_denied",
          message: "no_access: nothing",
          details: { code: "no_access" },
        },
        403,
      ),
    ).toMatchObject({ status: 403, code: "no_access", detail: "nothing" });
    expect(problemOfBody({ code: "internal", message: "boom" }, 500)).toEqual({
      status: 500,
      detail: "boom",
      rpcCode: "internal",
    });
  });

  it("reads the other members of the problem from the details, as members", () => {
    expect(
      problemOfBody(
        {
          code: "invalid_argument",
          message: "undeclared_variable: a blank is not a question",
          details: { at: "body", offset: 6, question: "Who?", rule: "declared", limit: 50 },
        },
        422,
      ),
    ).toEqual({
      status: 422,
      code: "undeclared_variable",
      detail: "a blank is not a question",
      rpcCode: "invalid_argument",
      at: "body",
      offset: 6,
      question: "Who?",
      rule: "declared",
      limit: 50,
      details: { at: "body", offset: 6, question: "Who?", rule: "declared", limit: 50 },
    });
    // a member of details never replaces the status or the words
    expect(
      problemOfBody(
        {
          code: "conflict",
          message: "stale: old",
          details: { status: 1, detail: "x", code: "stale" },
        },
        409,
      ),
    ).toMatchObject({ status: 409, code: "stale", detail: "old" });
  });

  it("reads what the edge answers in the old problem's JSON: its code, its words, its headers", async () => {
    const { calls } = chatClient(
      async () =>
        new Response(
          JSON.stringify({
            title: "Too Many Requests",
            status: 429,
            detail: "slow down",
            code: "rate_limited",
          }),
          {
            status: 429,
            headers: { "content-type": "application/problem+json", "Retry-After": "7" },
          },
        ),
      "http://x",
    );
    const { error, response } = await calls.listThreads({});
    expect(error).toMatchObject({ status: 429, code: "rate_limited", detail: "slow down" });
    expect(response.headers.get("retry-after")).toBe("7");
  });

  it("throws when the call could not be made at all", async () => {
    const { calls } = chatClient(async () => {
      throw new TypeError("network down");
    }, "http://x");
    await expect(calls.getMe({})).rejects.toThrow("network down");
  });
});

describe("a stream", () => {
  /** A body the test writes to: `send` is read by the client, `cut` ends it. */
  function body() {
    let controller!: ReadableStreamDefaultController<Uint8Array>;
    let cancelled = false;
    const stream = new ReadableStream<Uint8Array>({
      start(c) {
        controller = c;
      },
      cancel() {
        cancelled = true;
      },
    });
    return {
      stream,
      send: (bytes: Uint8Array) => controller.enqueue(bytes),
      cut: () => controller.close(),
      /** The connection is let go of: the reader cancelled the body, or the request was aborted (as `fetch` does). */
      cancelled: () => cancelled,
      aborted: () => {
        cancelled = true;
        try {
          controller.error(new DOMException("aborted", "AbortError"));
        } catch {
          // already closed
        }
      },
    };
  }
  const sequence = (stream: ReadableStream<Uint8Array>, status = 200) =>
    new Response(stream, { status, headers: { "content-type": "application/cbor-seq" } });
  /** The answer of a connection that is let go of when its request is aborted, as a real `fetch` does. */
  const serving = (live: ReturnType<typeof body>) => async (request: Request) => {
    request.signal.addEventListener("abort", () => live.aborted(), { once: true });
    return sequence(live.stream);
  };
  const event = (id: number | null, type: string): Frame => ({
    kind: "event",
    id,
    seq: null,
    event: { type },
  });

  it("is asked as a sequence of CBOR items, with the arguments in the body", async () => {
    let asked: Request | undefined;
    const live = body();
    const { frames } = chatClient(async (request) => {
      asked = request;
      return sequence(live.stream);
    }, "http://x");
    const reading = frames("connectThread", { threadId: "t", lastEventId: 4 })[
      Symbol.asyncIterator
    ]();
    live.send(item(event(5, "RUN_STARTED")));
    await reading.next();
    expect(asked?.method).toBe("POST");
    expect(new URL(asked?.url ?? "").pathname).toBe("/rpc/procedure.connectThread");
    expect(asked?.headers.get("accept")).toContain("application/cbor-seq");
    await reading.return?.(undefined);
  });

  it("gives each item as it arrives, a frame cut in two included, and ends with the body", async () => {
    const live = body();
    const { frames } = chatClient(serving(live), "http://x");
    const got: Frame[] = [];
    const done = (async () => {
      for await (const frame of frames("connectThread", { threadId: "t" })) got.push(frame);
    })();
    live.send(item(event(1, "RUN_STARTED")));
    await vi.waitFor(() => expect(got).toHaveLength(1));
    // the second item arrives in two reads, and is given when the second one completes it
    const second = item(event(2, "TEXT_MESSAGE_START"));
    live.send(second.slice(0, 3));
    await new Promise((r) => setTimeout(r, 10));
    expect(got).toHaveLength(1);
    live.send(second.slice(3));
    live.send(item({ kind: "keepalive", id: null, seq: null, event: null }));
    live.send(item({ kind: "cursor", id: null, seq: 9, event: null }));
    await vi.waitFor(() => expect(got).toHaveLength(4));
    live.cut();
    await done;
    expect(got.map((f) => f.kind)).toEqual(["event", "event", "keepalive", "cursor"]);
    expect(got[0]).toMatchObject({ id: 1, event: { type: "RUN_STARTED" } });
    expect(got[3]).toMatchObject({ seq: 9 });
  });

  it("says the stream is open when its answer begins, before any item", async () => {
    const live = body();
    const opened = vi.fn();
    const { frames } = chatClient(serving(live), "http://x");
    const reading = frames("connectThread", { threadId: "t" }, { onOpen: opened })[
      Symbol.asyncIterator
    ]();
    const first = reading.next();
    await vi.waitFor(() => expect(opened).toHaveBeenCalledTimes(1));
    live.send(item(event(1, "RUN_STARTED")));
    expect((await first).done).toBe(false);
    await reading.return?.(undefined);
  });

  it("lets go of the connection when the reader leaves", async () => {
    const live = body();
    const { frames } = chatClient(serving(live), "http://x");
    live.send(item(event(1, "RUN_STARTED")));
    for await (const _ of frames("runAgent", { agentId: "a", body: {} })) break;
    await vi.waitFor(() => expect(live.cancelled()).toBe(true));
  });

  it("ends when the signal aborts, and lets go of the connection", async () => {
    const live = body();
    const ctl = new AbortController();
    const { frames } = chatClient(serving(live), "http://x");
    const got: Frame[] = [];
    const done = (async () => {
      for await (const f of frames("connectThread", { threadId: "t" }, { signal: ctl.signal })) {
        got.push(f);
      }
    })();
    live.send(item(event(1, "RUN_STARTED")));
    await vi.waitFor(() => expect(got).toHaveLength(1));
    ctl.abort();
    await done;
    expect(got).toHaveLength(1);
    expect(live.cancelled()).toBe(true);
  });

  it("lets go of the connection on an abort even when the send never passes the signal on", async () => {
    const live = body();
    const ctl = new AbortController();
    // no listener on the request's signal: only the client can end the read
    const { frames } = chatClient(async () => sequence(live.stream), "http://x");
    const got: Frame[] = [];
    const done = (async () => {
      for await (const f of frames("connectThread", { threadId: "t" }, { signal: ctl.signal })) {
        got.push(f);
      }
    })();
    live.send(item(event(1, "RUN_STARTED")));
    await vi.waitFor(() => expect(got).toHaveLength(1));
    ctl.abort();
    await done;
    expect(got).toHaveLength(1);
    expect(live.cancelled()).toBe(true);
  });

  it("is refused before it opens as a 200 whose one item is the error: an RpcRefusal with the code and the words", async () => {
    const live = body();
    const { frames } = chatClient(serving(live), "http://x");
    live.send(refusal({ code: "conflict", message: "thread_busy: a run is open on this thread" }));
    live.cut();
    const failure = await (async () => {
      for await (const _ of frames("runAgent", { agentId: "a", body: {} })) {
        // nothing opens
      }
    })().catch((e: unknown) => e);
    expect(failure).toBeInstanceOf(RpcRefusal);
    expect((failure as RpcRefusal).problem).toMatchObject({
      status: 409,
      code: "thread_busy",
      detail: "a run is open on this thread",
      rpcCode: "conflict",
    });
  });

  it("is refused by the edge in the old problem's JSON, with its status", async () => {
    const { frames } = chatClient(
      async () =>
        new Response(JSON.stringify({ title: "Unauthorized", status: 401, detail: "sign in" }), {
          status: 401,
          headers: { "content-type": "application/problem+json" },
        }),
      "http://x",
    );
    const failure = await (async () => {
      for await (const _ of frames("connectThread", { threadId: "t" })) {
        // nothing opens
      }
    })().catch((e: unknown) => e);
    expect((failure as RpcRefusal).problem).toMatchObject({ status: 401, detail: "sign in" });
  });

  it("is refused through the public client too, by its own error classes", async () => {
    const live = body();
    live.send(refusal({ code: "not_found", message: "gone" }));
    live.cut();
    const { frames } = publicClient(async () => sequence(live.stream), "http://x");
    const failure = await (async () => {
      for await (const _ of frames("connectPublicSharedThread", { token: "t" })) {
        // nothing opens
      }
    })().catch((e: unknown) => e);
    expect((failure as RpcRefusal).problem).toMatchObject({ status: 404, detail: "gone" });
  });

  // ADR 0082, C3: a socket held open by a proxy or a dead NAT entry says nothing and never closes. The reader must let go of
  // it, so the caller can reopen from its last resume point.
  describe("the silence window", () => {
    afterEach(() => {
      vi.useRealTimers();
      vi.unstubAllGlobals();
    });

    /** A stream that says nothing, read with `silenceMs`; `state.ended` says when the reader let go of it. */
    function silent(silenceMs: number, live = body()) {
      const { frames } = chatClient(serving(live), "http://x");
      const state = { ended: false };
      const done = (async () => {
        for await (const _ of frames("connectThread", { threadId: "t" }, { silenceMs })) {
          // nothing to read
        }
        state.ended = true;
      })();
      return { state, done, live };
    }

    it("lets go of a body that says nothing for the window, and not a moment sooner", async () => {
      vi.useFakeTimers();
      const { state, done } = silent(100);
      await vi.advanceTimersByTimeAsync(99);
      expect(state.ended).toBe(false);
      await vi.advanceTimersByTimeAsync(1);
      await done;
      expect(state.ended).toBe(true);
    });

    it("is kept alive by a keep-alive item: only real silence is a dead stream", async () => {
      vi.useFakeTimers();
      const { state, done, live } = silent(100);
      const beats = setInterval(
        () => live.send(item({ kind: "keepalive", id: null, seq: null, event: null })),
        90,
      );
      for (let i = 0; i < 10; i++) {
        await vi.advanceTimersByTimeAsync(90);
        expect(state.ended).toBe(false);
      }
      clearInterval(beats);
      live.cut();
      await done;
      expect(state.ended).toBe(true);
    });

    // A hidden tab: browsers throttle timers and may pause the connection, so silence there is not real.
    describe("while the tab is hidden", () => {
      const fakeDocument = (state: "visible" | "hidden") => {
        const target = new EventTarget();
        const doc = Object.assign(target, { visibilityState: state });
        vi.stubGlobal("document", doc);
        return {
          set(next: "visible" | "hidden") {
            doc.visibilityState = next;
            target.dispatchEvent(new Event("visibilitychange"));
          },
        };
      };

      it("does not let go of a silent body that is hidden for longer than the window", async () => {
        vi.useFakeTimers();
        fakeDocument("hidden");
        const { state } = silent(100);
        await vi.advanceTimersByTimeAsync(1000);
        expect(state.ended).toBe(false);
      });

      it("restarts its clock when the tab becomes visible, and lets go after one full window", async () => {
        vi.useFakeTimers();
        const tab = fakeDocument("hidden");
        const { state, done } = silent(100);
        await vi.advanceTimersByTimeAsync(1000);
        tab.set("visible");
        await vi.advanceTimersByTimeAsync(99);
        expect(state.ended).toBe(false);
        await vi.advanceTimersByTimeAsync(1);
        await done;
        expect(state.ended).toBe(true);
      });

      it("stops counting when a visible tab becomes hidden", async () => {
        vi.useFakeTimers();
        const tab = fakeDocument("visible");
        const { state } = silent(100);
        await vi.advanceTimersByTimeAsync(50);
        tab.set("hidden");
        await vi.advanceTimersByTimeAsync(1000);
        expect(state.ended).toBe(false);
      });
    });
  });
});

describe("an upload (uploadAttachment, docs/api/attachments/request.md)", () => {
  it("is a CBOR POST of the file as bytes, and reads the answer's members", async () => {
    let seenRequest: { path: string; type: string | null; body: unknown } | undefined;
    const { upload } = chatClient(async (request) => {
      seenRequest = {
        path: new URL(request.url).pathname,
        type: request.headers.get("content-type"),
        body: decode(new Uint8Array(await request.clone().arrayBuffer())),
      };
      return new Response(
        encode({ sha256: "ab", size: 3, mediaType: "image/png", filename: "dot.png", url: "/u" }),
        { headers: { "content-type": "application/cbor" } },
      );
    }, "http://x");
    const out = await upload({
      threadId: "t1",
      data: Uint8Array.of(1, 2, 3),
      mediaType: "image/png",
      filename: "dot.png",
    });
    expect(seenRequest?.path).toBe("/rpc/procedure.uploadAttachment");
    expect(seenRequest?.type).toBe("application/cbor");
    // the bytes are a CBOR byte string, not an array of integers
    expect(seenRequest?.body).toEqual({
      threadId: "t1",
      data: Uint8Array.of(1, 2, 3),
      mediaType: "image/png",
      filename: "dot.png",
    });
    expect(out.data).toMatchObject({ sha256: "ab", size: 3, mediaType: "image/png" });
  });

  it("answers a refusal as its code and words, with the status", async () => {
    const { upload } = chatClient(
      async () =>
        new Response(encode({ code: "invalid_argument", message: "too_large: over 10 MiB" }), {
          status: 400,
          headers: { "content-type": "application/cbor" },
        }),
      "http://x",
    );
    const out = await upload({ threadId: "t1", data: Uint8Array.of(1) });
    expect(out.error).toMatchObject({ status: 400, code: "too_large", detail: "over 10 MiB" });
  });
});
