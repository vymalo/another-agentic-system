// The mock Web Push service of the local stack (dev/README.md, "Mock push service"; cargo xtask dev e2e notify). It plays the push service a browser
// gives a person (RFC 8030), over HTTPS with the stack's dev CA (dev/mock-push/init-tls.sh), and it checks what the orchestrator sends:
//
//   * the headers of the contract (docs/api/notifications-v1.md, "The Web Push request"): `Content-Encoding: aes128gcm`, `TTL` (a whole number
//     of seconds, at least 1), `Urgency` (RFC 8030 section 5.3), `Topic` (at most 32 characters of the URL-safe alphabet, when present);
//   * the VAPID `Authorization: vapid t=<jwt>, k=<public key>` (RFC 8292): an ES256 token that verifies with `k`, whose `aud` is this service's
//     own origin, whose `exp` is in the future and at most 24 hours away, and which has a `sub`;
//   * the body (RFC 8291): the `aes128gcm` header (salt, record size, the sender's public key as key id), and, when the person's device was
//     registered here (PUT /__admin/subscriptions/<name>: the device's private key and authentication secret, the test keypair of the
//     script), the plaintext, decrypted and parsed as JSON, and its padding (the plaintext, 0x02 and zeros to a multiple of 256).
//
// It answers 201 to a push that passed every check and 400 (with the reasons in the body) to one that did not; either way the request is
// recorded, with the reasons, so that a script reads what the orchestrator sent and a failure says why.
//
//   POST   /push/<name>                      a push to the endpoint `https://<this host>/push/<name>`
//   PUT    /__admin/subscriptions/<name>     {privateKey, authSecret, vapidPublicKey?}: base64url; the device's P-256 private scalar (32 octets),
//                                            its authentication secret (16 octets) and, to check `k` of every push to this name, the VAPID public key
//   GET    /__admin/deliveries[?name=<name>] every request that reached /push/, oldest first
//   DELETE /__admin/deliveries               forgets them (and the subscriptions)
//   /hooks/first-run, /__admin/first-run     the operator's sign-up hook (first-run-hook.mjs; cargo xtask dev e2e signup)
//   GET    /healthz                          200 (also on the plain-HTTP port, which serves nothing else)
//
// Dev only. No dependencies: node's own modules. It listens on TLS_PORT (8443, HTTPS, the certificate and key named by TLS_CERT_FILE and
// TLS_KEY_FILE) and on HEALTH_PORT (8080, plain HTTP, /healthz only, for the compose healthcheck).
import { createServer as createHttp } from 'node:http';
import { createServer as createHttps } from 'node:https';
import { readFileSync } from 'node:fs';
import { createECDH, createDecipheriv, createPublicKey, hkdfSync, verify } from 'node:crypto';
import { answerHook, createHook } from './first-run-hook.mjs';

const MAX_DELIVERIES = 1000;
const MAX_BODY = 8192;
const URGENCIES = new Set(['very-low', 'low', 'normal', 'high']);
const b64u = (buf) => Buffer.from(buf).toString('base64url');
const unb64u = (text) => Buffer.from(text, 'base64url');

/** The state of one mock: the registered devices, the recorded deliveries, and the sign-up hook with the secret it shares with the orchestrator. */
export function createState(hookSecret = '') {
  return { subscriptions: new Map(), deliveries: [], hook: createHook(hookSecret) };
}

/** `Authorization: vapid t=<jwt>, k=<key>` as the parts of it, or an error word. */
export function parseVapid(header) {
  const m = /^vapid\s+(.*)$/i.exec(header ?? '');
  if (!m) return { error: 'Authorization is not a vapid scheme' };
  const parts = {};
  for (const piece of m[1].split(',')) {
    const [k, ...rest] = piece.trim().split('=');
    parts[k] = rest.join('=');
  }
  if (!parts.t || !parts.k) return { error: 'the vapid scheme needs t and k' };
  return { token: parts.t, key: parts.k };
}

/** The reasons (empty when the token is good) that a VAPID token is not one: RFC 8292 sections 2 and 3. */
export function checkVapid(header, audience, expectedKey, nowSecs = Math.floor(Date.now() / 1000)) {
  const reasons = [];
  const parsed = parseVapid(header);
  if (parsed.error) return { reasons: [parsed.error] };
  const point = unb64u(parsed.key);
  if (point.length !== 65 || point[0] !== 4) return { reasons: ['k is not an uncompressed P-256 point'] };
  if (expectedKey && parsed.key !== expectedKey) reasons.push('k is not the VAPID public key the script expects');
  const pieces = parsed.token.split('.');
  if (pieces.length !== 3) return { reasons: [...reasons, 'the token is not a JWT'] };
  let head;
  let claims;
  try {
    head = JSON.parse(unb64u(pieces[0]).toString());
    claims = JSON.parse(unb64u(pieces[1]).toString());
  } catch {
    return { reasons: [...reasons, 'the token is not JSON'] };
  }
  if (head.alg !== 'ES256' || head.typ !== 'JWT') reasons.push('the header is not ES256 JWT');
  if (claims.aud !== audience) reasons.push(`aud is not ${audience}`);
  if (!Number.isInteger(claims.exp) || claims.exp <= nowSecs) reasons.push('exp is not in the future');
  else if (claims.exp > nowSecs + 24 * 3600) reasons.push('exp is more than 24 hours away');
  if (typeof claims.sub !== 'string' || !/^(mailto:|https:\/\/)/.test(claims.sub)) reasons.push('sub is not a mailto: or https: URI');
  try {
    const key = createPublicKey({ key: { kty: 'EC', crv: 'P-256', x: b64u(point.subarray(1, 33)), y: b64u(point.subarray(33)) }, format: 'jwk' });
    const ok = verify('sha256', Buffer.from(`${pieces[0]}.${pieces[1]}`), { key, dsaEncoding: 'ieee-p1363' }, unb64u(pieces[2]));
    if (!ok) reasons.push('the signature does not verify with k');
  } catch {
    reasons.push('the signature cannot be checked');
  }
  return { reasons, claims: { aud: claims.aud, sub: claims.sub, exp: claims.exp }, key: parsed.key };
}

/** The shape of an aes128gcm body (RFC 8188 section 2.1, RFC 8291 section 4), and the plaintext when `sub` is a registered device. */
export function openBody(body, sub) {
  const reasons = [];
  if (body.length < 21 + 65 + 17) return { reasons: ['the body is shorter than an aes128gcm header and one record'] };
  const salt = body.subarray(0, 16);
  const recordSize = body.readUInt32BE(16);
  const idLen = body[20];
  if (idLen !== 65) return { reasons: ['the key id is not an uncompressed P-256 point (65 octets)'] };
  const senderKey = body.subarray(21, 86);
  const record = body.subarray(86);
  if (recordSize < 18) reasons.push('the record size is under 18');
  if (recordSize > 4096) reasons.push('the record size is over 4096');
  if (86 + record.length > recordSize) reasons.push('the body is longer than one record');
  const shape = { salt: b64u(salt), recordSize, bodyLength: body.length };
  if (!sub) return { reasons, shape };
  try {
    const ua = createECDH('prime256v1');
    ua.setPrivateKey(unb64u(sub.privateKey));
    const uaPublic = ua.getPublicKey();
    const secret = ua.computeSecret(senderKey);
    const keyInfo = Buffer.concat([Buffer.from('WebPush: info\0'), uaPublic, senderKey]);
    const ikm = Buffer.from(hkdfSync('sha256', secret, unb64u(sub.authSecret), keyInfo, 32));
    const cek = Buffer.from(hkdfSync('sha256', ikm, salt, Buffer.from('Content-Encoding: aes128gcm\0'), 16));
    const nonce = Buffer.from(hkdfSync('sha256', ikm, salt, Buffer.from('Content-Encoding: nonce\0'), 12));
    const decipher = createDecipheriv('aes-128-gcm', cek, nonce);
    decipher.setAuthTag(record.subarray(record.length - 16));
    const padded = Buffer.concat([decipher.update(record.subarray(0, record.length - 16)), decipher.final()]);
    let end = padded.length;
    while (end > 0 && padded[end - 1] === 0) end -= 1;
    if (end === 0 || padded[end - 1] !== 2) return { reasons: [...reasons, 'the last record has no 0x02 delimiter'], shape };
    const plaintext = padded.subarray(0, end - 1);
    return { reasons, shape: { ...shape, paddedLength: padded.length, paddedToBlock: padded.length % 256 === 0 }, plaintext: plaintext.toString() };
  } catch {
    return { reasons: [...reasons, 'the body does not decrypt for the registered device'], shape };
  }
}

/** The reasons that the headers of a push are not those of the contract. */
export function checkHeaders(headers) {
  const reasons = [];
  if (headers['content-encoding'] !== 'aes128gcm') reasons.push('Content-Encoding is not aes128gcm');
  if (!/^[1-9][0-9]*$/.test(headers.ttl ?? '')) reasons.push('TTL is not a whole number of seconds of at least 1');
  if (headers.urgency !== undefined && !URGENCIES.has(headers.urgency)) reasons.push('Urgency is not one of RFC 8030');
  if (headers.topic !== undefined && !/^[A-Za-z0-9_-]{1,32}$/.test(headers.topic)) reasons.push('Topic is not 1 to 32 URL-safe characters');
  return reasons;
}

function readBody(req, limit) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    let size = 0;
    req.on('data', (chunk) => {
      size += chunk.length;
      if (size > limit) {
        reject(new Error('body too large'));
        req.destroy();
      } else chunks.push(chunk);
    });
    req.on('end', () => resolve(Buffer.concat(chunks)));
    req.on('error', reject);
  });
}

function send(res, status, body, headers = {}) {
  const text = body === undefined ? '' : typeof body === 'string' ? body : JSON.stringify(body);
  res.writeHead(status, { 'content-type': typeof body === 'string' ? 'text/plain' : 'application/json', ...headers });
  res.end(text);
}

/** The request handler of the TLS port. */
export function handler(state, origin) {
  return async (req, res) => {
    const url = new URL(req.url, 'https://mock-push.invalid');
    const path = url.pathname;
    try {
      if (req.method === 'GET' && path === '/healthz') return send(res, 200, 'ok');
      if (path.startsWith('/hooks/') || path.startsWith('/__admin/first-run')) {
        const body = await readBody(req, MAX_BODY);
        const answer = answerHook(state.hook, { method: req.method, path, query: url.searchParams, headers: req.headers, body });
        return answer ? send(res, answer.status, answer.body) : send(res, 404, { error: 'not found' });
      }
      const sub = /^\/__admin\/subscriptions\/([A-Za-z0-9_-]{1,64})$/.exec(path);
      if (sub && req.method === 'PUT') {
        const spec = JSON.parse((await readBody(req, MAX_BODY)).toString());
        if (unb64u(spec.privateKey ?? '').length !== 32 || unb64u(spec.authSecret ?? '').length !== 16) {
          return send(res, 400, { error: 'privateKey is 32 octets and authSecret 16, base64url' });
        }
        state.subscriptions.set(sub[1], { privateKey: spec.privateKey, authSecret: spec.authSecret, vapidPublicKey: spec.vapidPublicKey });
        return send(res, 200, { name: sub[1] });
      }
      if (path === '/__admin/deliveries' && req.method === 'GET') {
        const name = url.searchParams.get('name');
        return send(res, 200, state.deliveries.filter((d) => name === null || d.name === name));
      }
      if (path === '/__admin/deliveries' && req.method === 'DELETE') {
        state.deliveries.length = 0;
        state.subscriptions.clear();
        return send(res, 200, {});
      }
      const push = /^\/push\/([A-Za-z0-9_-]{1,64})$/.exec(path);
      if (push && req.method === 'POST') {
        const name = push[1];
        const body = await readBody(req, MAX_BODY);
        const device = state.subscriptions.get(name);
        const reasons = checkHeaders(req.headers);
        const vapid = checkVapid(req.headers.authorization, origin(req), device?.vapidPublicKey);
        reasons.push(...vapid.reasons);
        const opened = openBody(body, device);
        reasons.push(...opened.reasons);
        let payload;
        if (opened.plaintext !== undefined) {
          try {
            payload = JSON.parse(opened.plaintext);
          } catch {
            reasons.push('the plaintext is not JSON');
          }
        }
        const entry = {
          name,
          at: new Date().toISOString(),
          ok: reasons.length === 0,
          reasons,
          registered: device !== undefined,
          headers: {
            contentEncoding: req.headers['content-encoding'],
            ttl: req.headers.ttl,
            urgency: req.headers.urgency,
            topic: req.headers.topic,
          },
          vapid: vapid.claims,
          body: opened.shape,
          payload,
        };
        state.deliveries.push(entry);
        if (state.deliveries.length > MAX_DELIVERIES) state.deliveries.shift();
        if (reasons.length > 0) return send(res, 400, { reasons });
        return send(res, 201, undefined, { location: `${origin(req)}/messages/${name}` });
      }
      return send(res, 404, { error: 'not found' });
    } catch (error) {
      return send(res, 400, { error: String(error?.message ?? error) });
    }
  };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const state = createState(process.env.SIGNUP_HOOK_SECRET);
  const tlsPort = Number(process.env.TLS_PORT ?? 8443);
  const healthPort = Number(process.env.HEALTH_PORT ?? 8080);
  const origin = (req) => `https://${req.headers.host}`;
  const tls = createHttps(
    { cert: readFileSync(process.env.TLS_CERT_FILE ?? '/tls/server.pem'), key: readFileSync(process.env.TLS_KEY_FILE ?? '/tls/server-key.pem') },
    handler(state, origin),
  );
  tls.listen(tlsPort, '0.0.0.0', () => console.log(`mock-push: https on ${tlsPort}`));
  createHttp((req, res) => (req.url === '/healthz' ? send(res, 200, 'ok') : send(res, 404, 'not found'))).listen(healthPort, '0.0.0.0');
}
