// The shim between the orchestrator and the scripted `mock-model` (see the Dockerfile). Dev only.
import http from "node:http";
import { decode } from "./cbor.mjs";

const MEDIA = "application/vnd.another.cose+cbor-seq";
const UPSTREAM = process.env.UPSTREAM ?? "http://mock-model:8080";
const PORT = Number(process.env.PORT ?? 8080);
const MAX = 4 * 1024 * 1024;

/** The body of a single signed message: the third member of its `COSE_Sign1` array. */
export function unwrap(bytes) {
  const message = decode(bytes);
  if (!Array.isArray(message) || message.length !== 4 || !Buffer.isBuffer(message[2])) {
    throw new Error("not a signed single message");
  }
  return message[2];
}

function refuse(res, status, message) {
  res.writeHead(status, { "content-type": "application/json" });
  res.end(JSON.stringify({ error: { message } }));
}

export function handler(upstream = UPSTREAM) {
  return async (req, res) => {
    if (req.method === "GET" && req.url === "/healthz") {
      res.writeHead(200);
      res.end("ok");
      return;
    }
    const chunks = [];
    let size = 0;
    // Over the limit the rest is read and dropped: an answer while the body is still arriving would break the upload.
    for await (const chunk of req) {
      size += chunk.length;
      if (size <= MAX) chunks.push(chunk);
    }
    if (size > MAX) return refuse(res, 413, "too large");
    const body = Buffer.concat(chunks);
    const type = String(req.headers["content-type"] ?? "");
    if (!type.startsWith(MEDIA)) return refuse(res, 415, "the call is not signed on the compact wire");
    if (req.headers["stream-header"] !== undefined) {
      return refuse(res, 501, "a signed stream (a body over 4 KiB) is not unwrapped by this dev shim");
    }
    let inner;
    try {
      inner = unwrap(body);
    } catch (e) {
      return refuse(res, 400, String(e.message));
    }
    const headers = {};
    for (const [name, value] of Object.entries(req.headers)) {
      if (["host", "content-length", "content-type", "connection", "stream-header"].includes(name)) continue;
      headers[name] = value;
    }
    headers["content-type"] = "application/json";
    try {
      const answer = await fetch(upstream + req.url, { method: req.method, headers, body: inner });
      const out = Buffer.from(await answer.arrayBuffer());
      res.writeHead(answer.status, { "content-type": answer.headers.get("content-type") ?? "application/json" });
      res.end(out);
    } catch (e) {
      refuse(res, 502, `the mock model is unreachable: ${e.message}`);
    }
  };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  http.createServer(handler()).listen(PORT, "0.0.0.0", () => console.log(`model-unwrap on ${PORT}, upstream ${UPSTREAM}`));
}
