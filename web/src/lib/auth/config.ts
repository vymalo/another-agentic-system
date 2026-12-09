import { publicClient } from "@/lib/api/rpc";
import { atApi, runtimeReady } from "@/lib/runtime-config";
import { observeDate } from "./clock";
import type { BrowserAuthConfig } from "./types";

/*
 * Which kind of deployment this is, asked once per page load before the first API call (ADR 0054,
 * decision 7): `getPublicAuth` (`POST /public/rpc/procedure.getPublicAuth`) answers `{issuer, clientId, scope}` when the orchestrator has
 * the web sign in itself (browser mode), and 404 when it does not (edge mode: the cookie of
 * oauth2-proxy, as before). A network error is edge mode too. It is asked at the API's origin, which the
 * runtime configuration names when the page is not served by the API's edge (the desktop app).
 * A runtime configuration that names the issuer, the client and the scope is that answer, and nothing is
 * asked: the web behind an external edge, which answers no request without a credential.
 */

export const AUTH_CONFIG_PATH = "/public/rpc/procedure.getPublicAuth";

/**
 * The question goes out as it is, with no token and nothing stored (it is what decides whether there is a token to send, so
 * it cannot wait for the signed fetch), to the API's origin.
 */
const asker = publicClient(async (request) => {
  const res = await globalThis.fetch(
    await atApi(new Request(request, { cache: "no-store", credentials: "omit" })),
  );
  observeDate(res.headers.get("Date"));
  return res;
});

let known: BrowserAuthConfig | null | undefined;
let asking: Promise<BrowserAuthConfig | null> | undefined;
const listeners = new Set<() => void>();

const isLoopback = (host: string) => ["localhost", "127.0.0.1", "[::1]"].includes(host);

/** An issuer is https, or http on the loopback address (a local run, the mock): nothing else is trusted with a code. */
export function isUsableIssuer(issuer: string): boolean {
  try {
    const url = new URL(issuer);
    return url.protocol === "https:" || (url.protocol === "http:" && isLoopback(url.hostname));
  } catch {
    return false;
  }
}

/**
 * The orchestrator's answer, with the client of this build when the runtime configuration names one (the
 * desktop app signs in as its own public client; ADR 0047): the issuer and the scope stay the orchestrator's.
 */
function parse(body: unknown, ownClientId?: string): BrowserAuthConfig | null {
  if (typeof body !== "object" || body === null) return null;
  const { issuer, clientId, scope } = body as Record<string, unknown>;
  if (typeof issuer !== "string" || typeof clientId !== "string" || typeof scope !== "string") {
    return null;
  }
  if (!clientId || !isUsableIssuer(issuer)) return null;
  return { issuer, clientId: ownClientId ?? clientId, scope };
}

function settle(next: BrowserAuthConfig | null) {
  known = next;
  for (const listener of [...listeners]) listener();
  return next;
}

async function load(): Promise<BrowserAuthConfig | null> {
  try {
    const runtime = await runtimeReady();
    if (runtime.issuer && runtime.clientId && runtime.scope && isUsableIssuer(runtime.issuer)) {
      return settle({ issuer: runtime.issuer, clientId: runtime.clientId, scope: runtime.scope });
    }
    const { data } = await asker.calls.getPublicAuth({});
    return settle(data ? parse(data, runtime.clientId) : null);
  } catch {
    return settle(null);
  }
}

/** The answer, once it is in: the page's mode. Every call waits for the same single request. */
export function authReady(): Promise<BrowserAuthConfig | null> {
  if (known !== undefined) return Promise.resolve(known);
  asking ??= load();
  return asking;
}

/** The answer if the page has it: `undefined` while it is being asked, `null` in edge mode. */
export const browserAuth = (): BrowserAuthConfig | null | undefined => known;

export function subscribeAuthConfig(listener: () => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

/** Fixes the answer (a test, or a page that was told): `null` is edge mode, `undefined` asks again. */
export function setBrowserAuth(config: BrowserAuthConfig | null | undefined) {
  asking = undefined;
  if (config === undefined) {
    known = undefined;
    return;
  }
  settle(config);
}
