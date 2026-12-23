import { decode, encode } from "cborg";
import { authenticatedFetch, type Send } from "@/lib/auth/fetch";
import { runtimeReady } from "@/lib/runtime-config";
import type { FieldError } from "./types";

/*
 * The client of the Platform API (ADR 0045): `/v1/*` at `platformApiUrl`, in CBOR as first-party clients do,
 * signed like the orchestrator's calls (`lib/auth/fetch.ts`: DPoP in browser mode, the edge's cookie otherwise).
 * Every failure is a `PlatformError` whose `kind` the screens switch on. The server enforces every request.
 */

export const PERMISSION_AGENTS_READ = "platform:agents.read";

/** How long a request may take before the API counts as unreachable. */
const TIMEOUT_MS = 30_000;

export type PlatformErrorKind =
  | "unauthorized"
  | "forbidden"
  /** 503: the API answered that it cannot serve now. */
  | "unavailable"
  /** No answer from the API: the network, a gateway in front of it, or something that is not the API. */
  | "unreachable"
  | "failed";

export class PlatformError extends Error {
  readonly kind: PlatformErrorKind;
  /** The HTTP status; 0 when there was no answer. */
  readonly status: number;
  /** The problem's `type` slug (`forbidden`, `keys-unavailable`, ...). */
  readonly slug: string | undefined;
  /** 403: the permission the request lacked. */
  readonly permission: string | undefined;
  /** The name Refine reads the status by. */
  readonly statusCode: number;
  /** 422 and `breaks-agents`: the fields that were refused. */
  readonly fieldErrors: FieldError[];
  /** 409: the agents that stand in the way, when the person may be told. */
  readonly agents: string[];

  constructor(
    kind: PlatformErrorKind,
    status: number,
    message: string,
    more: {
      slug?: string;
      permission?: string;
      errors?: FieldError[];
      agents?: string[];
      cause?: unknown;
    } = {},
  ) {
    super(message, more.cause === undefined ? undefined : { cause: more.cause });
    this.name = "PlatformError";
    this.kind = kind;
    this.status = status;
    this.statusCode = status;
    this.slug = more.slug;
    this.permission = more.permission;
    this.fieldErrors = more.errors ?? [];
    this.agents = more.agents ?? [];
  }
}

export type Answer<T> = { data: T; etag: string | null };

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

async function body(res: Response): Promise<unknown> {
  const type = (res.headers.get("Content-Type") ?? "").split(";")[0]?.trim();
  try {
    if (type === "application/cbor") return decode(new Uint8Array(await res.arrayBuffer()));
    if (type === "application/json" || type === "application/problem+json") return await res.json();
  } catch {
    // a body cut short or garbled says nothing
  }
  return undefined;
}

const isFieldError = (v: unknown): v is FieldError =>
  isRecord(v) && typeof v.field === "string" && typeof v.message === "string";

async function refusal(res: Response): Promise<PlatformError> {
  const problem = await body(res);
  const p = isRecord(problem) ? problem : {};
  const slug = typeof p.type === "string" ? p.type.split(":").at(-1) : undefined;
  const detail = typeof p.detail === "string" ? p.detail : `the answer was ${res.status}`;
  const permission = typeof p.permission === "string" ? p.permission : undefined;
  const kind: PlatformErrorKind =
    res.status === 401
      ? "unauthorized"
      : res.status === 403
        ? "forbidden"
        : res.status === 503
          ? "unavailable"
          : // a gateway's answer, or a 404 of a server that does not route `/v1` to the API
            res.status === 502 || res.status === 504 || (res.status === 404 && !slug)
            ? "unreachable"
            : "failed";
  return new PlatformError(kind, res.status, detail, {
    ...(slug ? { slug } : {}),
    ...(permission ? { permission } : {}),
    errors: Array.isArray(p.errors) ? p.errors.filter(isFieldError) : [],
    agents: Array.isArray(p.agents) ? p.agents.filter((a) => typeof a === "string") : [],
  });
}

type Write = { method: "PUT" | "DELETE"; headers: Record<string, string>; body?: BodyInit };

async function request(
  path: `/v1/${string}`,
  accept: string,
  send: Send,
  write?: Write,
): Promise<Response> {
  const { platformApiUrl } = await runtimeReady();
  if (!platformApiUrl) throw new PlatformError("unreachable", 0, "no Platform API is configured");
  let res: Response;
  try {
    res = await send(
      new Request(`${platformApiUrl}${path}`, {
        ...(write ? { method: write.method, body: write.body ?? null } : {}),
        headers: { Accept: accept, ...write?.headers },
        cache: "no-store",
        signal: AbortSignal.timeout(TIMEOUT_MS),
      }),
    );
  } catch (cause) {
    throw new PlatformError("unreachable", 0, "the request got no answer", { cause });
  }
  if (!res.ok) throw await refusal(res);
  return res;
}

// anything else than the API (a page served for an unrouted path) is no answer of it
const foreign = (status: number) =>
  new PlatformError("unreachable", status, "the answer is not the API's");

/** `GET` a path of the Platform API. `is` says whether the decoded answer is what the caller reads. */
export async function platformGet<T>(
  path: `/v1/${string}`,
  is: (data: unknown) => data is T,
  send: Send = authenticatedFetch,
): Promise<Answer<T>> {
  const res = await request(path, "application/cbor", send);
  const data = await body(res);
  if (!is(data)) throw foreign(res.status);
  return { data, etag: res.headers.get("ETag") };
}

/**
 * `GET` an agent's YAML: the one answer of the API that is text. The API negotiates only between CBOR and JSON
 * (406 for a header that names neither), so CBOR is named too: the YAML stays as it is, a problem comes in CBOR.
 */
export async function platformGetYaml(
  path: `/v1/${string}`,
  send: Send = authenticatedFetch,
): Promise<Answer<string>> {
  const res = await request(path, "application/yaml, application/cbor", send);
  if (!(res.headers.get("Content-Type") ?? "").startsWith("application/yaml")) {
    throw foreign(res.status);
  }
  return { data: await res.text(), etag: res.headers.get("ETag") };
}

/** What a write is conditional on: the object not being there yet, or being the version that was read. */
export type Condition = { create: true } | { etag: string };

const conditional = (condition: Condition): Record<string, string> =>
  "create" in condition ? { "If-None-Match": "*" } : { "If-Match": condition.etag };

/** `PUT` a whole form. Nothing is retried: a refusal is the person's to read. */
export async function platformPut<T>(
  path: `/v1/${string}`,
  form: unknown,
  condition: Condition,
  is: (data: unknown) => data is T,
  send: Send = authenticatedFetch,
): Promise<Answer<T>> {
  const res = await request(path, "application/cbor", send, {
    method: "PUT",
    headers: { "Content-Type": "application/cbor", ...conditional(condition) },
    body: new Uint8Array(encode(form)),
  });
  const data = await body(res);
  if (!is(data)) throw foreign(res.status);
  return { data, etag: res.headers.get("ETag") };
}

/** `DELETE` the version that was read. The status: 204 is gone, 202 is accepted and not done yet. */
export async function platformDelete(
  path: `/v1/${string}`,
  etag: string,
  send: Send = authenticatedFetch,
): Promise<number> {
  const res = await request(path, "application/cbor", send, {
    method: "DELETE",
    headers: { "If-Match": etag },
  });
  return res.status;
}
