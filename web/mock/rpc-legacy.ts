import { CBOR_SEQ_TYPE, encodeValue, errorItem, rpcError, SseFrames } from "./rpc-front";
import { restCall, routeOf } from "./rpc-routes";

/*
 * Test support: a `fetch` for tests that stand in for the orchestrator with a handler written in the old routes' words
 * (`GET /api/threads/{id}`, an SSE body for `connect`), for an app that now sends procedures (ADR 0125). The call is the
 * table of `rpc-routes.ts` read forwards (the request the procedure stood for), the handler answers as the route did, and its
 * answer becomes the procedure's: a success is JSON in a 200 (an empty one is `{}`), a refusal is the old problem (which the
 * web reads as the RPC error it is), and the SSE of a stream is a sequence of CBOR frames, a refusal before it opens being its
 * one error item.
 */

export type Call = {
  method: string;
  /** The path of the route, without its query. */
  path: string;
  lastEventId?: string;
  /** `X-Vymalo-Device`: the push device of the page that opened a connect stream (ADR 0077). */
  deviceId?: string;
  body?: unknown;
};

export type Handler = (call: Call, request: Request) => Response | Promise<Response>;

/**
 * SSE (the route's answer) as the sequence of CBOR items the procedure answers. Like a real `fetch`, an aborted request lets go
 * of the body: the reader of the route's answer is cancelled, and the sequence ends in an `AbortError`.
 */
function sequenceOfSse(
  body: ReadableStream<Uint8Array>,
  signal: AbortSignal,
): ReadableStream<Uint8Array> {
  const reader = body.getReader();
  const frames = new SseFrames();
  return new ReadableStream<Uint8Array>({
    start(controller) {
      signal.addEventListener(
        "abort",
        () => {
          void reader.cancel().catch(() => {});
          try {
            controller.error(new DOMException("The operation was aborted.", "AbortError"));
          } catch {
            // already closed
          }
        },
        { once: true },
      );
    },
    async pull(controller) {
      for (;;) {
        const { done, value } = await reader.read();
        if (done) return void controller.close();
        const items = frames.push(value);
        if (items.length === 0) continue;
        for (const item of items) controller.enqueue(encodeValue(item, "cbor"));
        return;
      }
    },
    cancel: () => void reader.cancel().catch(() => {}),
  });
}

/** A `fetch` that serves the procedures through `handler`, which is written for the routes they replaced. */
export function legacyFetch(handler: Handler): { fetch: typeof fetch; calls: Call[] } {
  const calls: Call[] = [];
  const impl = async (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
    const request =
      input instanceof Request ? input : new Request(new URL(String(input), "http://x"), init);
    const url = new URL(request.url);
    const named = /^\/(public\/)?rpc\/procedure\.([A-Za-z0-9]+)$/.exec(url.pathname);
    const route = named ? routeOf(named[2] ?? "") : undefined;
    if (!route) {
      // not a procedure (a download, a file): the handler as it is
      const call: Call = { method: request.method, path: url.pathname };
      calls.push(call);
      return handler(call, request);
    }
    const sent = await request.clone().text();
    const args = (sent ? JSON.parse(sent) : {}) as Record<string, unknown>;
    const rest = restCall(route, args);
    const call: Call = {
      method: rest.method,
      path: rest.path,
      ...(rest.headers["Last-Event-ID"] !== undefined
        ? { lastEventId: rest.headers["Last-Event-ID"] }
        : {}),
      ...(rest.headers["X-Vymalo-Device"] !== undefined
        ? { deviceId: rest.headers["X-Vymalo-Device"] }
        : {}),
      ...(rest.body !== undefined ? { body: rest.body } : {}),
    };
    calls.push(call);
    const query = rest.query.toString();
    const legacy = new Request(`${url.origin}${rest.path}${query ? `?${query}` : ""}`, {
      method: rest.method,
      headers: { ...Object.fromEntries(request.headers), ...rest.headers },
      ...(rest.body !== undefined ? { body: JSON.stringify(rest.body) } : {}),
      signal: request.signal,
    });
    const answer = await handler(call, legacy);
    if (route.stream) {
      if (answer.ok && answer.body) {
        return new Response(sequenceOfSse(answer.body, request.signal), {
          status: 200,
          headers: { "content-type": CBOR_SEQ_TYPE },
        });
      }
      // the identity layer and the version check are in front of the procedures: their 401 and 426 are HTTP statuses
      // (the session refresh reads them), and a handler's refusal is a 200 whose one item is the error
      if (answer.status === 401 || answer.status === 426) return answer;
      const refused = await answer.json().catch(() => ({}));
      return new Response(new Uint8Array(errorItem(rpcError(answer.status, refused))), {
        status: 200,
        headers: { "content-type": CBOR_SEQ_TYPE },
      });
    }
    if (answer.ok) {
      const text = await answer.text();
      return new Response(text === "" ? "{}" : text, {
        status: 200,
        headers: { "content-type": "application/json" },
      });
    }
    return answer;
  };
  return { fetch: impl as typeof fetch, calls };
}
