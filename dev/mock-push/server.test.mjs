// The mock push service checks a push as RFC 8291 and RFC 8292 say. The tests make a push the way the orchestrator does (the sender side of
// RFC 8291 written again here, with node's crypto) and show the mock accepts it, reads its plaintext, and refuses each way it can be wrong.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { createECDH, createCipheriv, createHmac, generateKeyPairSync, hkdfSync, randomBytes, sign } from 'node:crypto';
import { createState, handler, openBody } from './server.mjs';

const b64u = (buf) => Buffer.from(buf).toString('base64url');
const ORIGIN = 'https://mock-push:8443';

function device() {
  const ecdh = createECDH('prime256v1');
  ecdh.generateKeys();
  // node drops the scalar's leading zeros: one key in 256 is shorter than the 32 octets the mock asks for.
  const scalar = Buffer.concat([Buffer.alloc(32), ecdh.getPrivateKey()]).subarray(-32);
  return { ecdh, privateKey: b64u(scalar), publicKey: ecdh.getPublicKey(), authSecret: randomBytes(16) };
}

function vapid(claims = {}) {
  const { privateKey, publicKey } = generateKeyPairSync('ec', { namedCurve: 'prime256v1' });
  const jwk = publicKey.export({ format: 'jwk' });
  const point = Buffer.concat([Buffer.from([4]), Buffer.from(jwk.x, 'base64url'), Buffer.from(jwk.y, 'base64url')]);
  const head = b64u(JSON.stringify({ typ: 'JWT', alg: 'ES256' }));
  const body = b64u(JSON.stringify({ aud: ORIGIN, exp: Math.floor(Date.now() / 1000) + 43200, sub: 'mailto:ops@example.test', ...claims }));
  const signature = sign('sha256', Buffer.from(`${head}.${body}`), { key: privateKey, dsaEncoding: 'ieee-p1363' });
  return { header: `vapid t=${head}.${body}.${b64u(signature)}, k=${b64u(point)}`, key: b64u(point) };
}

function encrypt(ua, plaintext) {
  const sender = createECDH('prime256v1');
  sender.generateKeys();
  const senderPublic = sender.getPublicKey();
  const salt = randomBytes(16);
  const secret = sender.computeSecret(ua.publicKey);
  const keyInfo = Buffer.concat([Buffer.from('WebPush: info\0'), ua.publicKey, senderPublic]);
  const ikm = Buffer.from(hkdfSync('sha256', secret, ua.authSecret, keyInfo, 32));
  const cek = Buffer.from(hkdfSync('sha256', ikm, salt, Buffer.from('Content-Encoding: aes128gcm\0'), 16));
  const nonce = Buffer.from(hkdfSync('sha256', ikm, salt, Buffer.from('Content-Encoding: nonce\0'), 12));
  let record = Buffer.concat([Buffer.from(plaintext), Buffer.from([2])]);
  record = Buffer.concat([record, Buffer.alloc((256 - (record.length % 256)) % 256)]);
  const cipher = createCipheriv('aes-128-gcm', cek, nonce);
  const sealed = Buffer.concat([cipher.update(record), cipher.final(), cipher.getAuthTag()]);
  const header = Buffer.alloc(21);
  salt.copy(header, 0);
  header.writeUInt32BE(4096, 16);
  header[20] = 65;
  return Buffer.concat([header, senderPublic, sealed]);
}

const HOOK_SECRET = 'a-test-secret-of-the-hook-0123456789';

async function withMock(run) {
  const state = createState(HOOK_SECRET);
  const server = createServer(handler(state, () => ORIGIN));
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const base = `http://127.0.0.1:${server.address().port}`;
  try {
    await run(base, state);
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
}

const register = (base, name, ua, vapidPublicKey) =>
  fetch(`${base}/__admin/subscriptions/${name}`, {
    method: 'PUT',
    body: JSON.stringify({ privateKey: ua.privateKey, authSecret: b64u(ua.authSecret), vapidPublicKey }),
  });

const post = (base, name, body, headers) => fetch(`${base}/push/${name}`, { method: 'POST', body, headers });

const good = (v, extra = {}) => ({ 'content-encoding': 'aes128gcm', ttl: '900', urgency: 'high', topic: 'abcdefghijklmnopqrstuvwxyz012345', authorization: v.header, ...extra });

test('a push made as the contract says is accepted, decrypted and recorded', async () => {
  await withMock(async (base) => {
    const ua = device();
    const v = vapid();
    await register(base, 'a', ua, v.key);
    const payload = { v: 1, id: 'n1', kind: 'needs_you', thread: 't1', count: 1 };
    const res = await post(base, 'a', encrypt(ua, JSON.stringify(payload)), good(v));
    assert.equal(res.status, 201);
    const seen = await (await fetch(`${base}/__admin/deliveries?name=a`)).json();
    assert.equal(seen.length, 1);
    assert.equal(seen[0].ok, true);
    assert.deepEqual(seen[0].payload, payload);
    assert.equal(seen[0].body.paddedToBlock, true);
    assert.equal(seen[0].headers.urgency, 'high');
    assert.equal(seen[0].vapid.aud, ORIGIN);
  });
});

test('a push to a device that was not registered is checked for its shape and recorded without a payload', async () => {
  await withMock(async (base) => {
    const ua = device();
    const res = await post(base, 'unknown', encrypt(ua, '{"v":1}'), good(vapid()));
    assert.equal(res.status, 201);
    const seen = await (await fetch(`${base}/__admin/deliveries`)).json();
    assert.equal(seen[0].registered, false);
    assert.equal(seen[0].payload, undefined);
  });
});

test('each way a push can be wrong is refused with its reason, and recorded', async () => {
  await withMock(async (base) => {
    const ua = device();
    const v = vapid();
    await register(base, 'a', ua, v.key);
    const body = encrypt(ua, '{"v":1}');
    const cases = [
      ['no Content-Encoding', good(v, { 'content-encoding': undefined }), body, /Content-Encoding/],
      ['no TTL', good(v, { ttl: '0' }), body, /TTL/],
      ['a bad Urgency', good(v, { urgency: 'now' }), body, /Urgency/],
      ['a long Topic', good(v, { topic: 'x'.repeat(33) }), body, /Topic/],
      ['no Authorization', good(v, { authorization: undefined }), body, /vapid/],
      ['another audience', good(vapid({ aud: 'https://elsewhere.example' })), body, /aud/],
      ['an expired token', good(vapid({ exp: 1 })), body, /exp is not in the future/],
      ['a token over 24 hours', good(vapid({ exp: Math.floor(Date.now() / 1000) + 90000 })), body, /24 hours/],
      ['no subject', good(vapid({ sub: 'ops' })), body, /sub/],
      ['another VAPID key than the registered one', good(vapid()), body, /expects/],
      ['a body for another device', good(v), encrypt(device(), '{"v":1}'), /does not decrypt/],
      ['a body that is no record', good(v), Buffer.from('plain'), /shorter/],
    ];
    for (const [what, headers, payload, reason] of cases) {
      const res = await post(base, 'a', payload, headers);
      assert.equal(res.status, 400, what);
      assert.match((await res.json()).reasons.join(' | '), reason, what);
    }
    const seen = await (await fetch(`${base}/__admin/deliveries`)).json();
    assert.equal(seen.length, cases.length);
    assert.ok(seen.every((d) => d.ok === false));
  });
});

test('a signature that is not the key\'s is refused', async () => {
  await withMock(async (base) => {
    const a = vapid();
    const b = vapid();
    const mixed = `${a.header.split(', k=')[0]}, k=${b.key}`;
    const res = await post(base, 'x', encrypt(device(), '{"v":1}'), good(a, { authorization: mixed }));
    assert.equal(res.status, 400);
    assert.match((await res.json()).reasons.join(' | '), /signature/);
  });
});

test('the deliveries are forgotten on request', async () => {
  await withMock(async (base) => {
    await post(base, 'a', encrypt(device(), '{"v":1}'), good(vapid()));
    await fetch(`${base}/__admin/deliveries`, { method: 'DELETE' });
    assert.deepEqual(await (await fetch(`${base}/__admin/deliveries`)).json(), []);
  });
});

test('the example of RFC 8291 (section 5 and appendix A, its keys are published and test-only) is decrypted to the RFC\'s plaintext', () => {
  const body = Buffer.from(
    'DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN',
    'base64url',
  );
  const opened = openBody(body, { privateKey: 'q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94', authSecret: 'BTBZMqHH6r4Tts7J_aSIgg' });
  assert.equal(opened.plaintext, 'When I grow up, I want to be a watermelon');
  assert.deepEqual(opened.reasons, []);
});

// The operator's sign-up hook (first-run-hook.mjs), asked the way the orchestrator asks it (docs/api/signup-hook/request.md).
const ADA = { version: 2, event: 'first_run', person: 'ada@example.com', subject: 'mock-1', email: 'ada@example.com' };

function ask(base, body, { secret = HOOK_SECRET, at = Math.floor(Date.now() / 1000), nonce = randomBytes(16).toString('hex') } = {}) {
  const text = JSON.stringify(body);
  const signature = createHmac('sha256', secret).update(`v1\n${at}\n${nonce}\n${text}`).digest('hex');
  const headers = { 'signup-hook-timestamp': `${at}`, 'signup-hook-nonce': nonce, 'signup-hook-signature': `v1=${signature}` };
  return fetch(`${base}/hooks/first-run`, { method: 'POST', body: text, headers });
}

const setAnswer = (base, person, answer) =>
  fetch(`${base}/__admin/first-run/answers/${encodeURIComponent(person)}`, { method: 'PUT', body: JSON.stringify({ answer }) });

test('the hook answers what the script set for the person, and denies anybody else', () =>
  withMock(async (base) => {
    assert.deepEqual(await (await ask(base, ADA)).json(), { decision: 'deny', reason: 'no_proof' });
    assert.equal((await setAnswer(base, ADA.person, 'allow')).status, 200);
    assert.deepEqual(await (await ask(base, ADA)).json(), { decision: 'allow' });
    await setAnswer(base, ADA.person, 'broken');
    assert.equal((await ask(base, ADA)).status, 500);
    assert.equal((await setAnswer(base, ADA.person, 'maybe')).status, 400);
    await ask(base, { ...ADA, person: 'bob@example.com' });
    const asked = await (await fetch(`${base}/__admin/first-run?person=${encodeURIComponent(ADA.person)}`)).json();
    assert.deepEqual(asked.map((q) => [q.ok, q.answer]), [[true, 'deny'], [true, 'allow'], [true, 'broken']]);
    assert.deepEqual(asked[0].body, ADA);
    await fetch(`${base}/__admin/first-run`, { method: 'DELETE' });
    assert.deepEqual(await (await fetch(`${base}/__admin/first-run`)).json(), []);
    assert.equal((await (await ask(base, ADA)).json()).decision, 'deny');
  }));

test('the hook refuses a question that is not signed, is old, is said twice or says too much', () =>
  withMock(async (base) => {
    await setAnswer(base, ADA.person, 'allow');
    const reasons = async (answer) => {
      const got = await answer;
      assert.equal(got.status, 401);
      return (await got.json()).reasons.join('; ');
    };
    assert.match(await reasons(ask(base, ADA, { secret: 'another' })), /signature/);
    assert.match(await reasons(ask(base, ADA, { at: Math.floor(Date.now() / 1000) - 301 })), /timestamp/);
    assert.match(await reasons(ask(base, ADA, { nonce: 'XYZ' })), /32 lowercase hex/);
    const nonce = randomBytes(16).toString('hex');
    assert.equal((await ask(base, ADA, { nonce })).status, 200);
    assert.match(await reasons(ask(base, ADA, { nonce })), /seen before/);
    assert.match(await reasons(ask(base, { ...ADA, version: 1 })), /version 2/);
    assert.match(await reasons(ask(base, { ...ADA, person: undefined })), /names no person/);
    assert.match(await reasons(ask(base, { ...ADA, token: 'x' })), /token/);
  }));
