import "fake-indexeddb/auto";
import { encode } from "cborg";
import { afterEach, describe, expect, it, vi } from "vitest";
import { authenticatedFetch, forgetRejectedToken, lastRejectedToken } from "@/lib/auth/fetch";
import { ALICE, openPage, signInAs } from "@/lib/auth/harness";
import { verifyProof } from "@/lib/auth/test-issuer";
import { parseRuntimeConfig, setRuntimeConfig } from "@/lib/runtime-config";
import { type PlatformError, platformGet } from "./client";
import type { Me } from "./types";

const PLATFORM = "https://app.test";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const isMe = (v: unknown): v is Me => Array.isArray((v as Me | undefined)?.permissions);

const cbor = (value: unknown, status = 200, headers: Record<string, string> = {}) =>
  new Response(new Uint8Array(encode(value)), {
    status,
    headers: { "Content-Type": "application/cbor", ...headers },
  });

const problem = (status: number, slug: string, extra: Record<string, unknown> = {}) =>
  cbor(
    { type: `urn:vymalo:agents:problem:${slug}`, title: slug, status, detail: "why", ...extra },
    status,
  );

const failure = async (res: Response | Error): Promise<PlatformError> => {
  setRuntimeConfig({ platformApiUrl: PLATFORM });
  const send = async () => {
    if (res instanceof Error) throw res;
    return res;
  };
  return platformGet("/v1/me", isMe, send).then(
    () => Promise.reject(new Error("it answered")),
    (e: PlatformError) => e,
  );
};

describe("the platformApiUrl key", () => {
  it("takes an origin and nothing else", () => {
    expect(parseRuntimeConfig({ platformApiUrl: PLATFORM })).toEqual({ platformApiUrl: PLATFORM });
    for (const platformApiUrl of ["", "/v1", `${PLATFORM}/v1`, "http://other.test", 1]) {
      expect(parseRuntimeConfig({ platformApiUrl })).toEqual({});
    }
  });
});

describe("the Platform API's client", () => {
  it("asks in CBOR, reads CBOR and keeps the ETag", async () => {
    setRuntimeConfig({ platformApiUrl: PLATFORM });
    const seen: Request[] = [];
    const answer = await platformGet("/v1/me", isMe, async (request) => {
      seen.push(request);
      return cbor({ permissions: ["platform:agents.read"] }, 200, { ETag: '"7"' });
    });
    expect(answer).toEqual({ data: { permissions: ["platform:agents.read"] }, etag: '"7"' });
    expect(seen[0]?.url).toBe(`${PLATFORM}/v1/me`);
    expect(seen[0]?.headers.get("Accept")).toBe("application/cbor");
  });

  it("maps a refusal to its kind", async () => {
    await expect(failure(problem(401, "invalid-token"))).resolves.toMatchObject({
      kind: "unauthorized",
      status: 401,
      slug: "invalid-token",
    });
    await expect(
      failure(problem(403, "forbidden", { permission: "platform:agents.read" })),
    ).resolves.toMatchObject({ kind: "forbidden", permission: "platform:agents.read" });
    await expect(failure(problem(503, "keys-unavailable"))).resolves.toMatchObject({
      kind: "unavailable",
    });
    await expect(failure(problem(500, "internal"))).resolves.toMatchObject({ kind: "failed" });
  });

  it("calls no answer, a gateway's answer and a page in the API's place unreachable", async () => {
    for (const res of [
      new TypeError("failed to fetch"),
      new Response("bad gateway", { status: 502 }),
      new Response("<html>", { status: 404, headers: { "Content-Type": "text/html" } }),
      new Response("<html>", { status: 200, headers: { "Content-Type": "text/html" } }),
    ]) {
      await expect(failure(res)).resolves.toMatchObject({ kind: "unreachable" });
    }
  });
});

describe("signing a Platform API call in browser mode", () => {
  it("carries Authorization: DPoP and a proof of the /v1 request", async () => {
    const page = openPage();
    await signInAs(page, ALICE);
    setRuntimeConfig({ platformApiUrl: PLATFORM });
    const seen: Request[] = [];
    await platformGet("/v1/me", isMe, (request) =>
      authenticatedFetch(request, async (signed) => {
        seen.push(signed);
        return cbor({ permissions: [] });
      }),
    );
    const sent = seen[0] as Request;
    const token = (sent.headers.get("Authorization") ?? "").replace(/^DPoP /, "");
    expect(sent.headers.get("Authorization")).toBe(`DPoP ${token}`);
    await verifyProof(
      sent.headers.get("DPoP") ?? "",
      { method: "GET", url: `${PLATFORM}/v1/me`, accessToken: token },
      Math.floor(Date.now() / 1000),
    );
  });

  it("sends no token to /v1 with no platformApiUrl, to another origin, or outside /v1", async () => {
    const page = openPage();
    await signInAs(page, ALICE);
    const sent = async (url: string) => {
      let request: Request | undefined;
      await authenticatedFetch(new Request(url), async (r) => {
        request = r;
        return new Response("{}");
      });
      return request?.headers.get("Authorization");
    };
    setRuntimeConfig({});
    expect(await sent(`${PLATFORM}/v1/me`)).toBeNull();
    setRuntimeConfig({ platformApiUrl: PLATFORM });
    expect(await sent("https://elsewhere.test/v1/me")).toBeNull();
    expect(await sent(`${PLATFORM}/v2/me`)).toBeNull();
    expect(await sent(`${PLATFORM}/v1me`)).toBeNull();
  });
});

describe("a Platform API that refuses the token (an audience it lacks)", () => {
  const refused = (error: string) =>
    cbor({ type: "urn:vymalo:agents:problem:invalid-token", status: 401 }, 401, {
      "WWW-Authenticate": `DPoP error="${error}"`,
    });

  it.each(["invalid_token", "invalid_dpop_proof"])(
    "costs the chat nothing (%s): no refresh, and the orchestrator gets the same token",
    async (error) => {
      const page = openPage();
      await signInAs(page, ALICE);
      forgetRejectedToken();
      setRuntimeConfig({ platformApiUrl: PLATFORM });
      const tokens: string[] = [];
      const answer = (res: () => Response) => (request: Request) =>
        authenticatedFetch(request, async (signed) => {
          tokens.push(signed.headers.get("Authorization") ?? "");
          return res();
        });
      // a page load and two "Try again"
      for (let i = 0; i < 3; i++) {
        await expect(
          platformGet(
            "/v1/me",
            isMe,
            answer(() => refused(error)),
          ),
        ).rejects.toMatchObject({ kind: "unauthorized" });
      }
      await answer(() => new Response("{}"))(new Request(`${PLATFORM}/rpc/procedure.getMe`));
      expect(page.issuer.grants()).toBe(0);
      expect(lastRejectedToken()).toBeUndefined();
      expect(new Set(tokens).size).toBe(1);
    },
  );
});
