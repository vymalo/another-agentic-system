// The mock model gateway of the prompt-statement scenario (ANR-1540, docs/api/prompt-statement-v1.md): an injector in front
// of the coder's model that adds no credential (the mock needs none) and **journals the headers of every model call**, so a
// scenario can see what the agent forwarded. It proxies to TARGET (the coder's model, `mock-openai`) and streams the answer
// back, SSE included.
//
//   GET    /__journal   the calls it has had, newest last: {at, method, url, headers, bodyBytes}
//   DELETE /__journal   empties the journal
//   GET    /health      ok
//   *      anything else  forwarded to TARGET with the same path, method and body
//
// It has no dependencies, only node's own modules. Local development only.

import http from "node:http";

const target = new URL(process.env.TARGET || "http://mock-openai:8080");
const port = Number(process.env.PORT || 8080);

/** @type {Array<{at: string, method: string, url: string, headers: Record<string, string | string[]>, bodyBytes: number}>} */
let journal = [];

const json = (res, status, value) => {
  const body = JSON.stringify(value);
  res.writeHead(status, { "content-type": "application/json", "content-length": Buffer.byteLength(body) });
  res.end(body);
};

const server = http.createServer((req, res) => {
  if (req.method === "GET" && req.url === "/__journal") return json(res, 200, { requests: journal });
  if (req.method === "DELETE" && req.url === "/__journal") {
    journal = [];
    res.writeHead(204);
    return res.end();
  }
  if (req.method === "GET" && ["/health", "/healthz", "/__health"].includes(req.url)) {
    res.writeHead(200, { "content-type": "text/plain" });
    return res.end("ok");
  }

  const chunks = [];
  req.on("data", (chunk) => chunks.push(chunk));
  req.on("end", () => {
    const body = Buffer.concat(chunks);
    const headers = {};
    for (const [name, value] of Object.entries(req.headers)) {
      if (name !== "host" && name !== "content-length") headers[name] = value;
    }
    journal.push({ at: new Date().toISOString(), method: req.method, url: req.url, headers, bodyBytes: body.length });

    const upstream = http.request(
      {
        hostname: target.hostname,
        port: target.port,
        path: req.url,
        method: req.method,
        headers: { ...headers, "content-length": body.length },
      },
      (answer) => {
        res.writeHead(answer.statusCode || 502, answer.headers);
        answer.pipe(res);
      },
    );
    upstream.on("error", (error) => {
      if (!res.headersSent) res.writeHead(502, { "content-type": "text/plain" });
      res.end(String(error));
    });
    upstream.end(body);
  });
});

server.listen(port, "0.0.0.0", () => {
  console.log(`mock-injector listening on ${port}, forwarding to ${target.origin}`);
});
