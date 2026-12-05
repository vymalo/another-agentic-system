import type http from "node:http";
import { decode, encode } from "cborg";
import { procedureOf, ROUTES, type Route, restCall } from "./rpc-routes";

/*
 * The mock serves the chat API as CrateStack RPC (ADR 0125), as the orchestrator does: `POST /rpc/procedure.<name>` behind the
 * identity layer and `POST /public/rpc/procedure.<name>` without it, in JSON or CBOR, and the `@stream` procedures as a
 * sequence of `AguiFrame` items.
 *
 * Its handlers are the routes the API had before, which the mock keeps as they were (`server.ts`); this file is the forwarder
 * in front of them, the same way as `orchestrator/crates/rpc`: a call's arguments become the request of the table
 * (`rpc-routes.ts`), the request is sent to the mock's own handler, and its answer becomes the procedure's output. A handler
 * is reached only that way: a removed route is a 404, which `internal()` tells from a forwarded call.
 */

export type Wire = "json" | "cbor";

export const JSON_TYPE = "application/json";
export const CBOR_TYPE = "application/cbor";
export const CBOR_SEQ_TYPE = "application/cbor-seq";

/** The body of a call, in the codec its `Content-Type` names. */
export function decodeBody(bytes: Buffer, contentType: string | undefined): unknown {
  if (bytes.length === 0) return {};
  if ((contentType ?? "").split(";")[0]?.trim() === CBOR_TYPE) return decode(bytes);
  return JSON.parse(bytes.toString("utf8"));
}

/** The codec an answer is written in: the first of JSON and CBOR the caller accepts (JSON when it says neither). */
export function wireOf(accept: string | undefined): Wire {
  const json = (accept ?? "").indexOf(JSON_TYPE);
  const cbor = (accept ?? "").replace(CBOR_SEQ_TYPE, "").indexOf(CBOR_TYPE);
  return cbor >= 0 && (json < 0 || cbor < json) ? "cbor" : "json";
}

/** Whether the caller reads a stream as it comes (`application/cbor-seq`), and not as one array. */
export const wantsSequence = (accept: string | undefined): boolean =>
  (accept ?? "").includes(CBOR_SEQ_TYPE);

export const encodeValue = (value: unknown, wire: Wire): Buffer =>
  wire === "cbor" ? Buffer.from(encode(value)) : Buffer.from(JSON.stringify(value));

const CODES: Readonly<Record<number, string>> = {
  400: "invalid_argument",
  406: "invalid_argument",
  412: "failed_precondition",
  413: "invalid_argument",
  415: "invalid_argument",
  401: "unauthenticated",
  403: "permission_denied",
  404: "not_found",
  409: "conflict",
  422: "invalid_argument",
  429: "resource_exhausted",
  503: "unavailable",
  504: "deadline_exceeded",
};

export type RpcErrorBody = { code: string; message: string; details?: Record<string, unknown> };

/** The members of a problem that an RPC error does not carry as details. */
const PROBLEM_MEMBERS = new Set(["type", "title", "status", "detail", "code"]);

/**
 * What CrateStack keeps of an old problem: its `code` leads the message (`<code>: <detail>`), and is in `details.code` of a
 * 401 and a 403. The other members of the problem (`at`, `offset`, `question`, `rule`, `limit`, ...) are the `details` of
 * every error (CrateStack 0.23.1, `orch-rpc`). Its headers are gone.
 */
export function rpcError(status: number, problem: unknown): RpcErrorBody {
  const p = (typeof problem === "object" && problem !== null ? problem : {}) as Record<
    string,
    unknown
  >;
  const words =
    typeof p.detail === "string"
      ? p.detail
      : typeof p.title === "string"
        ? p.title
        : `status ${status}`;
  const code = typeof p.code === "string" && p.code !== "" ? p.code : undefined;
  const details: Record<string, unknown> = {};
  for (const [member, value] of Object.entries(p)) {
    if (!PROBLEM_MEMBERS.has(member)) details[member] = value;
  }
  if (code && (status === 401 || status === 403)) details.code = code;
  return {
    code: CODES[status] ?? (status >= 500 ? "internal" : "failed_precondition"),
    message: code ? `${code}: ${words}` : words,
    ...(Object.keys(details).length > 0 ? { details } : {}),
  };
}

// ---- the frames of a stream ----------------------------------------------------------------------------------------

/** One item of a stream (`AguiFrame`): an event, a cursor, or a keep-alive. */
export type Frame = {
  kind: "event" | "cursor" | "keepalive";
  id: number | null;
  seq: number | null;
  event: unknown;
};

/**
 * Reads the SSE bytes of a handler as frames: a block with `data:` is an event (its `id:` is the frame's `id`, the resume
 * point), a block with an `id:` alone is a cursor, and a comment alone is a keep-alive. WHATWG rules: LF, CRLF or CR.
 */
export class SseFrames {
  private buffer = "";
  private decoder = new TextDecoder();
  private id: string | undefined;
  private data: string[] = [];
  private comment = false;
  private skipLf = false;

  push(chunk: Uint8Array): Frame[] {
    let text = this.decoder.decode(chunk, { stream: true });
    if (this.skipLf && text.startsWith("\n")) text = text.slice(1);
    this.skipLf = text.endsWith("\r");
    this.buffer += text;
    const out: Frame[] = [];
    let start = 0;
    for (let i = 0; i < this.buffer.length; i++) {
      const c = this.buffer[i];
      if (c !== "\n" && c !== "\r") continue;
      const frame = this.line(this.buffer.slice(start, i));
      if (c === "\r" && this.buffer[i + 1] === "\n") i++;
      start = i + 1;
      if (frame) out.push(frame);
    }
    this.buffer = this.buffer.slice(start);
    return out;
  }

  private line(text: string): Frame | undefined {
    if (text === "") {
      const { id, data, comment } = this;
      this.id = undefined;
      this.data = [];
      this.comment = false;
      if (data.length > 0) {
        const numeric = id !== undefined && /^\d+$/.test(id) ? Number(id) : null;
        return {
          kind: "event",
          id: numeric,
          seq: null,
          event: JSON.parse(data.join("\n")) as unknown,
        };
      }
      if (id !== undefined && /^\d+$/.test(id)) {
        return { kind: "cursor", id: null, seq: Number(id), event: null };
      }
      return comment ? { kind: "keepalive", id: null, seq: null, event: null } : undefined;
    }
    if (text.startsWith(":")) {
      this.comment = true;
      return undefined;
    }
    const colon = text.indexOf(":");
    const field = colon === -1 ? text : text.slice(0, colon);
    let value = colon === -1 ? "" : text.slice(colon + 1);
    if (value.startsWith(" ")) value = value.slice(1);
    if (field === "data") this.data.push(value);
    else if (field === "id") this.id = value;
    return undefined;
  }
}

/** The tag of the error item that ends a stream (`RPC_STREAM_ERROR_TAG`, 48900): `d9 bf 04`, then the error as CBOR. */
const ERROR_TAG = Buffer.from([0xd9, 0xbf, 0x04]);

export const errorItem = (error: RpcErrorBody): Buffer =>
  Buffer.concat([ERROR_TAG, Buffer.from(encode(error))]);

// ---- the forwarder -------------------------------------------------------------------------------------------------

export type Forwarding = {
  /** The port of the mock's own handler. */
  port: number;
  /** What marks a request as forwarded: the handlers refuse a removed route that does not carry it. */
  secret: string;
  /** Headers of the call that go on to the handler as they are (the session's cookie, the version, the revision). */
  pass: (name: string) => string | undefined;
  /** The profile the call's token was verified for (browser mode), which the handler cannot see in the forwarded request. */
  profile?: string | undefined;
};

export const RPC_HEADER = "x-mock-rpc";
export const PROFILE_HEADER = "x-mock-profile";

/** The procedure a request path names: `/rpc/procedure.<name>` or `/public/rpc/procedure.<name>`. */
export function procedureOfPath(
  path: string,
): { schema: "chat" | "public"; name: string } | undefined {
  const m = /^\/(public\/)?rpc\/procedure\.([A-Za-z0-9]+)$/.exec(path);
  return m ? { schema: m[1] ? "public" : "chat", name: m[2] ?? "" } : undefined;
}

/** What the handlers still serve as plain HTTP (ADR 0125): everything else of `/api/` and `/agui/` is a removed route. */
export function stillServed(method: string, path: string): boolean {
  if (method === "GET" && /^\/api\/threads\/[^/]+\/export$/.test(path)) return true;
  if (method === "GET" && /^\/api\/threads\/[^/]+\/artifacts\/[^/]+$/.test(path)) return true;
  if (method === "GET" && /^\/api\/shared\/[^/]+\/artifacts\/[^/]+$/.test(path)) return true;
  if (method === "GET" && /^\/api\/public\/shared\/[^/]+\/artifacts\/[^/]+$/.test(path))
    return true;
  if (method === "POST" && /^\/api\/threads\/[^/]+\/attachments$/.test(path)) return true;
  return false;
}

/** Whether a path is one the API had (`/api/`, `/agui/`) and a request for it, sent as such, is the removed route's. */
export const isOldApiPath = (path: string): boolean =>
  path.startsWith("/api/") || path.startsWith("/agui/");

/** Every procedure of the table, for the 404 of an unknown one. */
export const KNOWN = new Set(ROUTES.map((r) => `${r.schema}:${r.name}`));

export { procedureOf };

/** The request to the handler a call stands for. */
export function forwardedRequest(
  route: Route,
  args: Record<string, unknown>,
  how: Forwarding,
): { options: http.RequestOptions; body: string | undefined } {
  const call = restCall(route, args);
  const query = call.query.toString();
  const headers: Record<string, string> = { [RPC_HEADER]: how.secret };
  for (const name of ["cookie", "x-client-version", "x-web-revision", "user-agent"]) {
    const value = how.pass(name);
    if (value !== undefined) headers[name] = value;
  }
  if (how.profile !== undefined) headers[PROFILE_HEADER] = how.profile;
  Object.assign(headers, call.headers);
  headers.accept = route.stream ? "text/event-stream" : JSON_TYPE;
  const body = call.body === undefined ? undefined : JSON.stringify(call.body);
  if (body !== undefined) {
    headers["content-type"] = JSON_TYPE;
    headers["content-length"] = String(Buffer.byteLength(body));
  }
  return {
    options: {
      host: "127.0.0.1",
      port: how.port,
      method: call.method,
      path: query ? `${call.path}?${query}` : call.path,
      headers,
    },
    body,
  };
}
