/*
 * What the edge of a deployment does for the admin area, for the platform tests: `/v1/*` goes to the real Platform API with
 * a bearer token, everything else to the mock orchestrator. The token is the mock issuer's, for the permissions the cookie
 * `platform-permissions` names: a real signature over them, which the Platform API checks itself.
 *
 *   tsx e2e-platform/edge.ts
 */
import http from "node:http";
import { API, EDGE_PORT, ISSUER, ORCHESTRATOR, PERMISSIONS_COOKIE } from "./env";

function permissions(req: http.IncomingMessage): string | undefined {
  for (const pair of (req.headers.cookie ?? "").split(";")) {
    const [name, value] = pair.trim().split("=");
    if (name === PERMISSIONS_COOKIE) return decodeURIComponent(value ?? "");
  }
  return undefined;
}

async function token(roles: string): Promise<string> {
  const res = await fetch(`${ISSUER}/token`, {
    method: "POST",
    body: new URLSearchParams({
      grant_type: "client_credentials",
      client_id: "dev-chat",
      client_secret: "dev-client-secret",
      user: "admin@example.com",
      roles,
    }),
  });
  if (!res.ok) throw new Error(`the mock issuer answered ${res.status}`);
  return ((await res.json()) as { access_token: string }).access_token;
}

async function forward(req: http.IncomingMessage, res: http.ServerResponse) {
  const platform = req.url?.startsWith("/v1/") ?? false;
  const roles = platform ? permissions(req) : undefined;
  const target = new URL(req.url ?? "/", platform ? API : ORCHESTRATOR);
  const headers: http.OutgoingHttpHeaders = { ...req.headers, host: target.host };
  if (platform) delete headers.cookie;
  if (roles !== undefined) headers.authorization = `Bearer ${await token(roles)}`;
  const upstream = http.request(target, { method: req.method, headers }, (answer) => {
    res.writeHead(answer.statusCode ?? 502, answer.headers);
    answer.pipe(res);
  });
  upstream.on("error", () => (res.headersSent ? res.destroy() : res.writeHead(502).end()));
  res.on("close", () => upstream.destroy());
  req.pipe(upstream);
}

http
  .createServer((req, res) => {
    if (req.url === "/healthz") return void res.end("ok\n");
    forward(req, res).catch(() => (res.headersSent ? res.destroy() : res.writeHead(502).end()));
  })
  .listen(EDGE_PORT, "127.0.0.1");
