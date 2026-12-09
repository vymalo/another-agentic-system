import { decode, decodeFirst, encode } from "cborg";
import { rpcError } from "./rpc-front";
import { argsOf, procedureOf, ROUTES } from "./rpc-routes";

/*
 * Test support: the calls of the API as the tests wrote them before ADR 0125 (`GET /api/threads`, `POST /agui/agents/{id}`),
 * sent as the procedures that replaced them. A test keeps its words and proves its behaviour through `/rpc`: the request is the
 * table of `rpc-routes.ts` read backwards, and the answer is turned back into what the route answered (a problem for a
 * refusal, SSE for a stream; a file (ADR 0133) is read from its frames and answered with the bytes and the headers of its head,
 * an upload is sent as CBOR). What is not a procedure (the mock's own routes) is sent as it is.
 *
 * What a procedure does not keep shows as it is: a success is 200 (it was 201, 202 or 204), and a problem has a `code`, a
 * `detail` and a `status`, and its other members are the `details` of the error.
 */

const SEQUENCE = "application/cbor-seq";
const ERROR_TAG = [0xd9, 0xbf, 0x04];

type RpcError = { code?: string; message?: string; details?: Record<string, unknown> };

/** The old problem an RPC error says: `<code>: <detail>` leads the message, and 401 and 403 carry the code in `details`. */
export function problemOf(status: number, error: RpcError): Record<string, unknown> {
  const message = typeof error.message === "string" ? error.message : "";
  const lead = /^([a-z][a-z0-9_]*): ([\s\S]*)$/.exec(message);
  const inDetails = typeof error.details?.code === "string" ? error.details.code : undefined;
  const code = inDetails ?? lead?.[1];
  const detail = lead && (inDetails === undefined || inDetails === lead[1]) ? lead[2] : message;
  const { code: _code, ...extras } = error.details ?? {};
  return { ...extras, title: error.code ?? "error", status, detail, ...(code ? { code } : {}) };
}

/** The status a CrateStack code stands for (an item of a stream carries no status of its own). */
export const statusOfCode = (code: string | undefined): number =>
  ({
    invalid_argument: 422,
    unauthenticated: 401,
    permission_denied: 403,
    not_found: 404,
    conflict: 409,
    aborted: 409,
    failed_precondition: 412,
    resource_exhausted: 429,
    unavailable: 503,
    deadline_exceeded: 504,
  })[code ?? ""] ?? 500;

const problemResponse = (status: number, problem: Record<string, unknown>) =>
  new Response(JSON.stringify(problem), {
    status,
    headers: { "content-type": "application/problem+json" },
  });

export type Frame = { kind: string; id?: number | null; seq?: number | null; event?: unknown };

/** The SSE text of a frame, as the route wrote it. */
export function sseOf(frame: Frame): string {
  if (frame.kind === "event") {
    return `${frame.id == null ? "" : `id: ${frame.id}\n`}data: ${JSON.stringify(frame.event)}\n\n`;
  }
  if (frame.kind === "cursor") return `id: ${frame.seq}\n\n`;
  return ": keepalive\n\n";
}

/** A body of CBOR items (`application/cbor-seq`) as the SSE of the route it stood for; a refusal item ends it as a problem. */
function sequenceAsSse(body: ReadableStream<Uint8Array>): Promise<Response> {
  const reader = body.getReader();
  const encoder = new TextEncoder();
  let pending: Uint8Array = new Uint8Array(0);
  /** The items complete in `pending`, taken out of it. */
  const items = (): ({ frame: Frame } | { error: RpcError })[] => {
    const out: ({ frame: Frame } | { error: RpcError })[] = [];
    for (;;) {
      if (pending.length === 0) return out;
      const tagged = ERROR_TAG.every((b, i) => pending[i] === b);
      const from = tagged ? 3 : 0;
      try {
        const [value, rest] = decodeFirst(pending.subarray(from));
        pending = rest;
        out.push(tagged ? { error: value as RpcError } : { frame: value as Frame });
      } catch {
        return out; // an item that is not whole yet
      }
    }
  };
  const read = async () => {
    const { done, value } = await reader.read();
    if (done) return undefined;
    const next = new Uint8Array(pending.length + value.length);
    next.set(pending);
    next.set(value, pending.length);
    pending = next;
    return items();
  };
  // the first item says whether the stream opened: a refusal is its one item, an error
  return (async () => {
    let first: ({ frame: Frame } | { error: RpcError })[] | undefined = [];
    while (first !== undefined && first.length === 0) first = await read();
    const head = first?.[0];
    if (head && "error" in head) {
      const status = statusOfCode(head.error.code);
      return problemResponse(status, problemOf(status, head.error));
    }
    let carry = first ?? [];
    const stream = new ReadableStream<Uint8Array>({
      async pull(controller) {
        for (;;) {
          const batch = carry.length > 0 ? carry : await read();
          carry = [];
          if (batch === undefined) return void controller.close();
          let wrote = false;
          for (const item of batch) {
            if (!("frame" in item)) continue;
            controller.enqueue(encoder.encode(sseOf(item.frame)));
            wrote = true;
          }
          if (wrote) return;
        }
      },
      cancel: () => void reader.cancel().catch(() => {}),
    });
    return new Response(stream, { status: 200, headers: { "content-type": "text/event-stream" } });
  })();
}

const normal = (headers: Headers) => (name: string) => headers.get(name);

type FileItem = {
  kind: string;
  mediaType?: string | null;
  contentDisposition?: string | null;
  cacheControl?: string | null;
  etag?: string | null;
  location?: string | null;
  data?: Uint8Array | null;
};

/** The `filename` of a `Content-Disposition` (quoted, with `\\` escaping the next character, or bare). */
function filenameOf(disposition: string | null): string | undefined {
  const m = /;\s*filename=(?:"((?:[^"\\]|\\.)*)"|([^;]*))/i.exec(disposition ?? "");
  if (!m) return undefined;
  return (m[1] ?? m[2] ?? "").replace(/\\(.)/g, "$1").trim();
}

/** The answer of a file procedure (a body of `FileFrame` items) as the route answered: the bytes, the head's headers or a redirect. */
function fileAsResponse(bytes: Uint8Array): Response {
  const items: ({ item: FileItem } | { error: RpcError })[] = [];
  let rest = bytes;
  while (rest.length > 0) {
    const tagged = ERROR_TAG.every((b, i) => rest[i] === b);
    const [value, after] = decodeFirst(rest.subarray(tagged ? 3 : 0));
    rest = after;
    items.push(tagged ? { error: value as RpcError } : { item: value as FileItem });
  }
  const first = items[0];
  if (!first || "error" in first) {
    const status = statusOfCode(first?.error.code);
    return problemResponse(status, problemOf(status, first?.error ?? {}));
  }
  const head = first.item;
  const headers = new Headers();
  const put = (name: string, value: string | null | undefined) => {
    if (value) headers.set(name, value);
  };
  if (head.kind === "redirect") {
    put("location", head.location);
    put("cache-control", head.cacheControl);
    headers.set("referrer-policy", "no-referrer");
    return new Response(null, { status: 302, headers });
  }
  put("content-type", head.mediaType);
  put("content-disposition", head.contentDisposition);
  put("cache-control", head.cacheControl);
  put("etag", head.etag);
  const pieces: Uint8Array[] = [];
  for (const entry of items.slice(1)) {
    if ("error" in entry) return problemResponse(502, problemOf(502, entry.error));
    if (entry.item.data) pieces.push(entry.item.data);
  }
  const body = new Uint8Array(pieces.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of pieces) {
    body.set(p, at);
    at += p.length;
  }
  headers.set("content-length", String(body.length));
  return new Response(body, { status: 200, headers });
}

/**
 * `send` (a `fetch`) for the old routes: a request for a route the table knows goes as its procedure, and the answer comes back as
 * the route's.
 */
export function overRpc(send: typeof fetch = globalThis.fetch): typeof fetch {
  return (async (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
    const request = new Request(input, init);
    const url = new URL(request.url);
    const found = procedureOf(request.method, url.pathname);
    if (!found) return send(request);
    const { route, params } = found;
    const text = route.body && request.method !== "GET" ? await request.clone().text() : "";
    let given: unknown;
    let raw: string | undefined;
    try {
      given = text ? (JSON.parse(text) as unknown) : undefined;
    } catch {
      // a body that is not JSON is not an argument either: the procedure's endpoint is sent it as it is, and refuses it
      raw = text;
    }
    const type = request.headers.get("content-type");
    if (text && type && !type.includes("json")) raw = text;
    const args = argsOf(route, params, url.searchParams, normal(request.headers), given);
    if (route.upload) {
      // the raw body is the file; its type and name are arguments (ADR 0133)
      const type = request.headers.get("content-type");
      const name = filenameOf(request.headers.get("content-disposition"));
      if (type) args.mediaType = type;
      if (name !== undefined) args.filename = name;
      args.data = new Uint8Array(await request.clone().arrayBuffer());
    }
    const headers = new Headers(request.headers);
    // a body that is not JSON is sent as it came, with the type it came with: the endpoint refuses it
    if (route.upload) headers.set("content-type", "application/cbor");
    else if (raw === undefined) headers.set("content-type", "application/json");
    headers.delete("content-disposition");
    headers.set("accept", route.stream || route.file ? SEQUENCE : "application/json");
    for (const [, header] of route.headers) headers.delete(header);
    headers.delete("content-length");
    const prefix = route.schema === "public" ? "/public" : "";
    const answer = await send(
      new Request(`${url.origin}${prefix}/rpc/procedure.${route.name}`, {
        method: "POST",
        headers,
        body: route.upload ? Buffer.from(encode(args)) : (raw ?? JSON.stringify(args)),
        signal: request.signal,
      }),
    );
    if (!answer.ok) {
      // the identity layer and the edge answer in the old problem's JSON; a handler's refusal is an RPC error
      const body = await answer.text();
      let parsed: unknown;
      try {
        parsed = JSON.parse(body);
      } catch {
        parsed = undefined;
      }
      if ((answer.headers.get("content-type") ?? "").includes("problem+json")) {
        return new Response(body, { status: answer.status, headers: answer.headers });
      }
      return problemResponse(answer.status, problemOf(answer.status, (parsed ?? {}) as RpcError));
    }
    if (route.file) return fileAsResponse(new Uint8Array(await answer.arrayBuffer()));
    if (route.stream) {
      if (!answer.body) return answer;
      return sequenceAsSse(answer.body);
    }
    return new Response(await answer.text(), {
      status: answer.status,
      headers: {
        "content-type": "application/json",
        // what the schema's answers always say (ADR 0125): never kept, never indexed
        ...(answer.headers.get("cache-control")
          ? { "cache-control": answer.headers.get("cache-control") ?? "" }
          : {}),
        ...(answer.headers.get("x-robots-tag")
          ? { "x-robots-tag": answer.headers.get("x-robots-tag") ?? "" }
          : {}),
      },
    });
  }) as typeof fetch;
}

/** Decodes CBOR (a unary call asked for it). */
export const cborValue = (bytes: Uint8Array): unknown => decode(bytes);

/**
 * The status a refusal has as the caller sees it, for a route that was answered with `status` before ADR 0125. A call keeps its
 * own. A `@stream` procedure that is refused before it opens answers 200 with one error item, whose code is all that is left of
 * the status: 400, 413 and 422 are `invalid_argument`, and the call turns it back as 422.
 */
export function refusalStatus(template: string, method: string, status: number): number {
  const route = ROUTES.find((r) => r.path === template && r.verb === method.toUpperCase());
  return route?.stream ? statusOfCode(rpcError(status, {}).code) : status;
}
