import * as chatApi from "./generated/chat/src/index";
import { outputShapes as chatShapes } from "./generated/chat/src/shapes";
import * as publicApi from "./generated/public/src/index";
import { outputShapes as publicShapes } from "./generated/public/src/shapes";
import { streamCodec } from "./stream-codec";
import { type Absent, NULLABLE_MEMBERS } from "./types";
import { uploadCodec } from "./upload-codec";

/*
 * The chat API as the web calls it (ADR 0125): CrateStack RPC, through the clients `pnpm gen:api` generates from
 * `orchestrator/schema/*.cstack`. `POST /rpc/procedure.<name>` is behind the identity layer, `POST
 * /public/rpc/procedure.<name>` is not. The generated clients make the calls; this file is what the app puts around them.
 *
 * - A call answers `{ data, error, response }`, the shape the app's hooks have always read (`Outcome`): an RPC error is an
 *   `ApiProblem` in `error` and its HTTP status in `response.status`, and a call that could not be made at all (the
 *   network, a malformed answer) throws. A success is always `200` and says no more: the status of a success carries
 *   nothing (it was `201`, `202` or `204`), a refusal carries the `code` and `detail` of a problem and its other members
 *   (`at`, `offset`, `question`, `rule`, `limit`, ...) as `details`, which `problemOfBody` reads back as members, and no header.
 * - CrateStack writes an optional member that is absent as `null`. The app reads it as absent, as it always did, so
 *   `absent()` takes the `null` members of every typed object out of an answer; a free-form JSON member is left whole,
 *   and so are the few members whose `null` is an answer (`NULLABLE_MEMBERS`).
 * - Calls are made in JSON. The `@stream` procedures answer a sequence of CBOR items (`application/cbor-seq`), which the
 *   generated runtime reads one item at a time as the bytes arrive (`frames()`), so they are made with `streamCodec`, which
 *   writes JSON and reads CBOR.
 * - The calls go out through the `send` the caller gives, the app's authenticated `fetch` (DPoP over `POST` and the
 *   procedure's URL) or a reader's. The generated runtime wants an absolute origin: it is a placeholder, and the request
 *   that is sent has the path only, which the page's origin (or `apiOrigin`, `runtime-config.ts`) completes.
 */

export type Send = (request: Request) => Promise<Response>;

/** What is left of a problem when it is an RPC error: the status of the answer, its `code`, and the words. */
export type ApiProblem = {
  status: number;
  /** The old problem's `code` (`thread_active`, `session_closed`, ...): the lead of the message, or `details.code` of a 401 or a 403. */
  code?: string;
  /** The words after the code. */
  detail: string;
  /** CrateStack's own code (`not_found`, `conflict`, ...). */
  rpcCode: string;
  details?: unknown;
  /** The other members of the old problem, which the error carries as `details` (CrateStack 0.23.1): where the fault is. */
  at?: string;
  offset?: number;
  question?: string;
  rule?: string;
  offered?: unknown;
  limit?: number;
  inUse?: number;
  max?: number;
  reason?: string;
  minClientVersion?: string;
  /** Any other member of `details`, as sent. */
  [member: string]: unknown;
};

export type Outcome<T> =
  | { data: T; error?: undefined; response: { ok: true; status: number; headers: Headers } }
  | {
      data?: undefined;
      error: ApiProblem;
      response: { ok: false; status: number; headers: Headers };
    };

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

/** The HTTP status a CrateStack code stands for, for an error that arrives with no status of its own (an item of a stream). */
const STATUS_OF: Readonly<Record<string, number>> = {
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
  internal: 500,
};

/** The members of a problem that an RPC error does not carry as details. */
const EDGE_MEMBERS: ReadonlySet<string> = new Set(["type", "title", "status", "detail", "code"]);

/** The code CrateStack uses for an answer's status, for a problem the edge wrote (see `asRpcError`). */
function rpcCodeOf(status: number): string {
  if (status === 401) return "unauthenticated";
  if (status === 403) return "permission_denied";
  if (status === 404) return "not_found";
  if (status === 409) return "conflict";
  if (status === 429) return "resource_exhausted";
  if (status === 503) return "unavailable";
  if (status === 504) return "deadline_exceeded";
  return status >= 500
    ? "internal"
    : status === 400 || status === 422
      ? "invalid_argument"
      : "failed_precondition";
}

const LEADS = /^([a-z][a-z0-9_]*(?:[.-][a-z0-9_]+)*): ([\s\S]*)$/;

/** The problem an RPC error body says: `details.code` for a 401 or a 403, else the code that leads the message. */
export function problemOfBody(
  body: { code: string; message: string; details?: unknown },
  status: number,
): ApiProblem {
  const lead = LEADS.exec(body.message);
  const inDetails =
    isRecord(body.details) && typeof body.details.code === "string" ? body.details.code : undefined;
  const code = inDetails ?? lead?.[1];
  const detail =
    lead && (inDetails === undefined || inDetails === lead[1]) ? lead[2] : body.message;
  // the members of the old problem other than its code are the members of `details`: read them back as members
  const extras = isRecord(body.details)
    ? Object.fromEntries(Object.entries(body.details).filter(([member]) => member !== "code"))
    : {};
  return {
    ...extras,
    status,
    ...(code ? { code } : {}),
    detail: detail ?? body.message,
    rpcCode: body.code,
    ...(body.details !== undefined ? { details: body.details } : {}),
  };
}

/** A refusal: an RPC error from a call, or the one item a `@stream` that was refused answers with. */
export class RpcRefusal extends Error {
  constructor(readonly problem: ApiProblem) {
    super(problem.detail);
    this.name = "RpcRefusal";
  }
}

// The two generated clients each have their own error classes: told apart by name, not by `instanceof`.
type RpcErrorLike = Error & {
  body: { code: string; message: string; details?: unknown };
  status: number;
  headers?: Headers;
};
const rpcError = (e: unknown): e is RpcErrorLike =>
  e instanceof Error && e.name === "CratestackRpcError";
const streamError = (e: unknown): e is Omit<RpcErrorLike, "status"> =>
  e instanceof Error && e.name === "CratestackRpcStreamError";

function refusalOf(error: unknown): ApiProblem | undefined {
  if (rpcError(error)) return problemOfBody(error.body, error.status);
  if (streamError(error)) return problemOfBody(error.body, STATUS_OF[error.body.code] ?? 500);
  if (error instanceof RpcRefusal) return error.problem;
  return undefined;
}

// ---- nulls ------------------------------------------------------------------------------------------------------------

type Shape = { readonly nested: Readonly<Record<string, string>> };

/**
 * `value` without the `null` members of its typed objects: `shape` names the model (a key of the generated `wireShapes`),
 * and the members it nests are walked the same way. A member that is not a model (a string, a free-form JSON value,
 * whose `null`s are values) is left as it is.
 */
export function absent(
  value: unknown,
  shape: string | undefined,
  shapes: Readonly<Record<string, Shape>>,
): unknown {
  const model = shape === undefined ? undefined : shapes[shape];
  if (model === undefined) return value;
  if (Array.isArray(value)) return value.map((item) => absent(item, shape, shapes));
  if (!isRecord(value)) return value;
  const out: Record<string, unknown> = {};
  for (const [key, member] of Object.entries(value)) {
    if (member === null && !NULLABLE_MEMBERS.has(key)) continue;
    out[key] = absent(member, model.nested[key], shapes);
  }
  return out;
}

// ---- the calls --------------------------------------------------------------------------------------------------------

type CallOptions = { signal?: AbortSignal };

/** The procedures that answer a stream: read with `frames()`, never with a call. */
const STREAMS = [
  "runAgent",
  "connectThread",
  "connectSharedThread",
  "connectPublicSharedThread",
] as const;
/**
 * The procedures that answer a file (ADR 0133): a stream of `FileFrame` (a head, then the pieces, or a redirect), read with
 * `files()`. The uploads are procedures of the schema too, but a file in a call is CBOR (`Bytes` is an array of integers in
 * JSON), so `chatClient` makes `uploadAttachment` as `upload`, with its own codec (docs/api/attachments/request.md).
 */
const FILE_STREAMS = [
  "exportThread",
  "readArtifact",
  "readSharedArtifact",
  "readFile",
  "readPublicSharedArtifact",
] as const;
const UPLOADS = ["uploadAttachment", "uploadFile"] as const;
type StreamName =
  | (typeof STREAMS)[number]
  | (typeof FILE_STREAMS)[number]
  | (typeof UPLOADS)[number];
const NOT_CALLS: readonly string[] = [...STREAMS, ...FILE_STREAMS, ...UPLOADS];

type Calls<P> = {
  [M in Exclude<keyof P, StreamName>]: P[M] extends (
    args: infer A,
    options?: infer _O,
  ) => Promise<infer R>
    ? (args: A, options?: CallOptions) => Promise<Outcome<Absent<R>>>
    : never;
};

/** The placeholder origin the generated runtime builds its URLs on; `viaRequests` drops it. */
export const RPC_ORIGIN = "http://rpc.invalid";

/**
 * An error the edge answers in the old problem's JSON (`application/problem+json`: the identity layer's 401, a version
 * that is too old, a rate limit) as the RPC error the generated runtime reads, in the codec it asked for. The
 * runtime keeps the status, so the code and the words get through (`problemOfBody`).
 */
async function asRpcError(res: Response, codec: chatApi.CratestackRpcCodec): Promise<Response> {
  if (res.ok || !(res.headers.get("content-type") ?? "").includes("application/problem+json"))
    return res;
  let problem: unknown;
  try {
    problem = await res.clone().json();
  } catch {
    return res;
  }
  if (!isRecord(problem)) return res;
  const code = typeof problem.code === "string" ? problem.code : undefined;
  const words =
    typeof problem.detail === "string"
      ? problem.detail
      : typeof problem.title === "string"
        ? problem.title
        : `status ${res.status}`;
  // the other members of the problem (`at`, `offset`, ...) are the details, with its code
  const details: Record<string, unknown> = {};
  for (const [member, value] of Object.entries(problem)) {
    if (!EDGE_MEMBERS.has(member)) details[member] = value;
  }
  if (code) details.code = code;
  const headers = new Headers(res.headers);
  headers.set("content-type", codec.contentType);
  headers.delete("content-length");
  return new Response(
    codec.encode({
      code: rpcCodeOf(res.status),
      message: code ? `${code}: ${words}` : words,
      ...(Object.keys(details).length > 0 ? { details } : {}),
    }),
    { status: res.status, statusText: res.statusText, headers },
  );
}

/** What a caller of a stream is told as it goes: when the answer's headers arrive, before any item. */
const announce = new WeakMap<AbortSignal, () => void>();

/**
 * `res` with its body let go of when `signal` aborts, whatever `send` does with the signal. A `Request` follows the signal it
 * is made with through a weak reference, so a request nothing else holds can lose the abort (and a `send` of the app's own
 * may not pass it on): the read waiting for the next item would then wait for ever. The abort cancels the source, which ends
 * the read as the end of the body.
 */
function endsWith(res: Response, signal: AbortSignal): Response {
  if (res.body === null) return res;
  const reader = res.body.getReader();
  const letGo = () => void reader.cancel().catch(() => {});
  if (signal.aborted) letGo();
  else signal.addEventListener("abort", letGo, { once: true });
  const body = new ReadableStream<Uint8Array>({
    async pull(controller) {
      try {
        const next = await reader.read();
        if (next.done) {
          signal.removeEventListener("abort", letGo);
          controller.close();
        } else controller.enqueue(next.value);
      } catch (e) {
        signal.removeEventListener("abort", letGo);
        controller.error(e);
      }
    },
    cancel(reason) {
      signal.removeEventListener("abort", letGo);
      return reader.cancel(reason);
    },
  });
  return new Response(body, {
    status: res.status,
    statusText: res.statusText,
    headers: res.headers,
  });
}

/**
 * `fetch` for the generated runtime: the request it describes, with the path only (after `baseUrl`, which a test gives),
 * sent through `send`.
 */
function viaRequests(send: Send, codec: chatApi.CratestackRpcCodec, baseUrl: string): typeof fetch {
  return async (input, init) => {
    const target = new URL(input instanceof Request ? input.url : String(input));
    const res = await send(new Request(`${baseUrl}${target.pathname}${target.search}`, init));
    if (res.ok && init?.signal) announce.get(init.signal)?.();
    return asRpcError(res.ok && init?.signal ? endsWith(res, init.signal) : res, codec);
  };
}

/** A call as an `Outcome`: its answer with the `null` members read as absent, or the refusal it ended in. */
async function settle(
  run: () => Promise<unknown>,
  shape: string | undefined,
  wire: Readonly<Record<string, Shape>>,
): Promise<Outcome<unknown>> {
  try {
    const value = await run();
    return {
      data: absent(value, shape, wire),
      response: { ok: true, status: 200, headers: new Headers() },
    };
  } catch (e) {
    if (rpcError(e)) {
      return {
        error: problemOfBody(e.body, e.status),
        // only the headers of an answer the edge wrote (a rate limit's `Retry-After`): a handler's are not carried
        response: { ok: false, status: e.status, headers: e.headers ?? new Headers() },
      };
    }
    throw e;
  }
}

function callsOf<P extends object>(
  procedures: P,
  shapes: Readonly<Record<string, string>>,
  wire: Readonly<Record<string, Shape>>,
): Calls<P> {
  const out: Record<string, unknown> = {};
  const proto = Object.getPrototypeOf(procedures) as object;
  for (const name of Object.getOwnPropertyNames(proto)) {
    if (name === "constructor" || NOT_CALLS.includes(name)) continue;
    const method = (procedures as Record<string, unknown>)[name];
    if (typeof method !== "function") continue;
    out[name] = (args: unknown, options?: CallOptions): Promise<Outcome<unknown>> =>
      settle(() => method.call(procedures, args, options ?? {}), shapes[name], wire);
  }
  return out as Calls<P>;
}

/** An upload (`uploadAttachment`): a file in CBOR (docs/api/attachments/request.md), answered as every call is. */
export type Upload = (
  args: chatApi.UploadAttachmentArgs,
  options?: CallOptions,
) => Promise<Outcome<Absent<chatApi.Attachment>>>;

export type ChatCalls = Calls<chatApi.ProceduresApi>;
export type PublicCalls = Calls<publicApi.ProceduresApi>;

/** Who streams the frames of a procedure: `runAgent` and the connects. */
export type FrameArgs = {
  runAgent: chatApi.RunAgentArgs;
  connectThread: chatApi.ConnectThreadArgs;
  connectSharedThread: chatApi.ConnectSharedThreadArgs;
};
export type PublicFrameArgs = {
  connectPublicSharedThread: publicApi.ConnectPublicSharedThreadArgs;
};

export type Frame = chatApi.AguiFrame;

/** One item of a file (ADR 0133): `head` (its type, name, size), then `data` pieces; or one `redirect` to a presigned URL. */
export type FileFrame = chatApi.FileFrame;

/** The arguments of the files of the signed-in schema. */
export type FileArgs = {
  exportThread: chatApi.ExportThreadArgs;
  readArtifact: chatApi.ReadArtifactArgs;
  readSharedArtifact: chatApi.ReadSharedArtifactArgs;
  readFile: chatApi.ReadFileArgs;
};
export type PublicFileArgs = { readPublicSharedArtifact: publicApi.ReadPublicSharedArtifactArgs };

export type Files = <N extends keyof FileArgs>(
  name: N,
  args: FileArgs[N],
  options?: { signal?: AbortSignal },
) => AsyncGenerator<FileFrame>;
export type PublicFiles = <N extends keyof PublicFileArgs>(
  name: N,
  args: PublicFileArgs[N],
  options?: { signal?: AbortSignal },
) => AsyncGenerator<FileFrame>;

export type FrameOptions = {
  signal?: AbortSignal;
  /** Called once when the answer's headers arrive, before the first item: the stream is open. */
  onOpen?: () => void;
  /**
   * How long the stream may say nothing at all (no item, a keep-alive included) before it is let go of: it ends as an
   * ordinary end, which the caller reopens from its last resume point. A hidden tab counts no silence: the browser
   * throttles its timers and may pause the connection, so the quiet is not the stream's; becoming visible restarts a
   * whole window. Absent: the stream waits for ever.
   */
  silenceMs?: number;
};

export type Frames = <N extends keyof FrameArgs>(
  name: N,
  args: FrameArgs[N],
  options?: FrameOptions,
) => AsyncGenerator<Frame>;
export type PublicFrames = <N extends keyof PublicFrameArgs>(
  name: N,
  args: PublicFrameArgs[N],
  options?: FrameOptions,
) => AsyncGenerator<Frame>;

/** A timer that is re-armed by each item, and does not run while the tab is hidden (`FrameOptions.silenceMs`). */
function silence(ms: number | undefined, fire: () => void) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const hidden = () => typeof document !== "undefined" && document.visibilityState === "hidden";
  const rearm = () => {
    if (ms === undefined) return;
    clearTimeout(timer);
    if (hidden()) return;
    timer = setTimeout(fire, ms);
  };
  const listening = ms !== undefined && typeof document !== "undefined";
  if (listening) document.addEventListener("visibilitychange", rearm);
  return {
    rearm,
    stop() {
      clearTimeout(timer);
      if (listening) document.removeEventListener("visibilitychange", rearm);
    },
  };
}

/**
 * The items of a `@stream` procedure, one at a time as they are read from the body, never after it is whole. Leaving the
 * loop (or an abort, or the silence window) lets go of the connection. A refusal before the stream opens (a 200 whose one item
 * is an error, or an HTTP error of the edge) and a failure of the stream are thrown as an `RpcRefusal`; an abort is an end.
 */
function framesOf(runtime: chatApi.CratestackRpcRuntime) {
  return async function* (
    name: string,
    args: unknown,
    options: FrameOptions = {},
  ): AsyncGenerator<unknown> {
    const ctl = new AbortController();
    const abort = () => ctl.abort();
    if (options.signal?.aborted) ctl.abort();
    else options.signal?.addEventListener("abort", abort, { once: true });
    if (options.onOpen) announce.set(ctl.signal, options.onOpen);
    const quiet = silence(options.silenceMs, abort);
    const items = runtime
      .stream<unknown>(`procedure.${name}`, args, { signal: ctl.signal })
      [Symbol.asyncIterator]();
    try {
      quiet.rearm();
      for (;;) {
        const step = await items.next();
        if (step.done) return;
        quiet.rearm();
        yield step.value;
      }
    } catch (e) {
      if (ctl.signal.aborted) return;
      const problem = refusalOf(e);
      throw problem ? new RpcRefusal(problem) : e;
    } finally {
      quiet.stop();
      options.signal?.removeEventListener("abort", abort);
      ctl.abort();
      await items.return?.(undefined).catch(() => {});
    }
  };
}

/** The chat API (`POST /rpc/procedure.<name>`) through `send`. */
export function chatClient(
  send: Send,
  baseUrl = "",
): { calls: ChatCalls; frames: Frames; files: Files; upload: Upload } {
  const json = new chatApi.CratestackRpcRuntime(RPC_ORIGIN, {
    codec: chatApi.jsonRpcCodec,
    fetch: viaRequests(send, chatApi.jsonRpcCodec, baseUrl),
    basePath: "",
  });
  const seq = new chatApi.CratestackRpcRuntime(RPC_ORIGIN, {
    codec: streamCodec,
    fetch: viaRequests(send, streamCodec, baseUrl),
    basePath: "",
  });
  const cbor = new chatApi.CratestackRpcRuntime(RPC_ORIGIN, {
    codec: uploadCodec,
    fetch: viaRequests(send, uploadCodec, baseUrl),
    basePath: "",
  });
  const uploads = new chatApi.ChatClient(cbor).procedures;
  return {
    calls: callsOf(new chatApi.ChatClient(json).procedures, chatShapes, chatApi.wireShapes),
    frames: framesOf(seq) as Frames,
    files: framesOf(seq) as Files,
    upload: (args, options) =>
      settle(
        () => uploads.uploadAttachment(args, options ?? {}),
        chatShapes.uploadAttachment,
        chatApi.wireShapes,
      ) as Promise<Outcome<Absent<chatApi.Attachment>>>,
  };
}

/** The operations with no sign-in (`POST /public/rpc/procedure.<name>`) through `send`. */
export function publicClient(
  send: Send,
  baseUrl = "",
): { calls: PublicCalls; frames: PublicFrames; files: PublicFiles } {
  const json = new publicApi.CratestackRpcRuntime(RPC_ORIGIN, {
    codec: publicApi.jsonRpcCodec,
    fetch: viaRequests(send, publicApi.jsonRpcCodec, baseUrl),
    basePath: "/public",
  });
  const seq = new publicApi.CratestackRpcRuntime(RPC_ORIGIN, {
    codec: streamCodec,
    fetch: viaRequests(send, streamCodec, baseUrl),
    basePath: "/public",
  });
  return {
    calls: callsOf(new publicApi.PublicClient(json).procedures, publicShapes, publicApi.wireShapes),
    frames: framesOf(seq as unknown as chatApi.CratestackRpcRuntime) as PublicFrames,
    files: framesOf(seq as unknown as chatApi.CratestackRpcRuntime) as PublicFiles,
  };
}
