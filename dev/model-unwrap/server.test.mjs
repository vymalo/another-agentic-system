// `node --test dev/model-unwrap`: the shim unwraps the message a real leaf signed (a fixture made by `orch-leaf`'s `sign_call`), forwards
// its JSON and the headers, refuses what is not signed, and says 501 to a stream.
import assert from "node:assert/strict";
import http from "node:http";
import test from "node:test";
import { handler } from "./server.mjs";

const MEDIA = "application/vnd.another.cose+cbor-seq; v=1";
const FIXTURE =
  "hFhxpQEyBEgApln0EEKG1joAARFvLzoAARFxowEZEAACAQMBOgABEXKpBBprFJ9JB1ApC+6O4LFlqc8Y70e5wMfzIAEiMiQvJXBhcHBsaWNhdGlvbi9qc29uJ2RQT1NUKG0vdjEvcmVzcG9uc2VzKWNyZXGgWCN7Im1vZGVsIjoibW9jay10aXRsZSIsImlucHV0IjoiaGkifVhAKibcAR8AkymTlLZfIJOCL1DmO4nflXUKcF0j/e1+IdYSm42Q21jHfp2w0+SNwWrQSNDTDFS5tRdk2WDS/xWkDw==";

function listen(server) {
  return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server.address().port)));
}

async function rig() {
  const seen = [];
  const upstream = http.createServer((req, res) => {
    const chunks = [];
    req.on("data", (c) => chunks.push(c));
    req.on("end", () => {
      seen.push({ url: req.url, headers: req.headers, body: Buffer.concat(chunks).toString() });
      res.writeHead(200, { "content-type": "application/json" });
      res.end('{"ok":true}');
    });
  });
  const up = await listen(upstream);
  const shim = http.createServer(handler(`http://127.0.0.1:${up}`));
  const port = await listen(shim);
  return { seen, port, close: () => { upstream.close(); shim.close(); } };
}

test("a signed message reaches the mock as its JSON, with the person's headers", async () => {
  const r = await rig();
  const res = await fetch(`http://127.0.0.1:${r.port}/v1/responses`, {
    method: "POST",
    headers: { "content-type": MEDIA, "prompt-binding": "bind", "prompt-user-signature": "sig" },
    body: Buffer.from(FIXTURE, "base64"),
  });
  assert.equal(res.status, 200);
  assert.deepEqual(r.seen.map((s) => [s.url, s.body, s.headers["prompt-binding"], s.headers["content-type"]]), [
    ["/v1/responses", '{"model":"mock-title","input":"hi"}', "bind", "application/json"],
  ]);
  r.close();
});

test("a call that is not signed is refused, and a signed stream is a 501", async () => {
  const r = await rig();
  let res = await fetch(`http://127.0.0.1:${r.port}/v1/responses`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: "{}",
  });
  assert.equal(res.status, 415);
  res = await fetch(`http://127.0.0.1:${r.port}/v1/responses`, {
    method: "POST",
    headers: { "content-type": MEDIA, "stream-header": "x" },
    body: Buffer.from(FIXTURE, "base64"),
  });
  assert.equal(res.status, 501);
  assert.equal(r.seen.length, 0);
  r.close();
});

test("a body over the limit is read to its end, then refused with 413", async () => {
  const r = await rig();
  const req = http.request({ host: "127.0.0.1", port: r.port, path: "/v1/responses", method: "POST", headers: { "content-type": MEDIA } });
  let answered = false;
  const answer = new Promise((resolve, reject) => {
    req.on("response", (res) => {
      answered = true;
      res.resume();
      resolve(res.statusCode);
    });
    req.on("error", reject);
  });
  // over the 4 MiB limit, with the upload still open
  req.write(Buffer.alloc(5 * 1024 * 1024));
  await new Promise((resolve) => setTimeout(resolve, 500));
  assert.equal(answered, false, "answered while the body was still arriving");
  req.end(Buffer.alloc(3 * 1024 * 1024));
  assert.equal(await answer, 413);
  assert.equal(r.seen.length, 0);
  r.close();
});
