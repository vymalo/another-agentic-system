// The operator's sign-up hook of the local stack (docs/api/signup-hook.md, `mode: verify`; cargo xtask dev e2e signup). The orchestrator speaks
// to a hook over https only, and `mock-push` is the one https service of the stack, so the hook is a route of it.
//
// It does what the contract asks of a hook: it recomputes the signature over the raw body, refuses a timestamp more than 300 seconds away and a
// nonce it has seen, and checks that the body is version 2 and holds nothing but the person. Such a question is a 401, with the reasons.
//
//   POST   /hooks/first-run                      the question; the answer is what the script set for the person, `deny` when it set nothing
//   PUT    /__admin/first-run/answers/<person>   {"answer": "allow" | "deny" | "broken"}: `broken` is a 500
//   GET    /__admin/first-run[?person=<person>]  every question, oldest first: {person, ok, reasons, answer, body}
//   DELETE /__admin/first-run                    forgets the questions and the answers (not the nonces)
import { createHmac, timingSafeEqual } from 'node:crypto';

const SKEW_SECS = 300;
const MAX_QUESTIONS = 1000;
const ANSWERS = new Set(['allow', 'deny', 'broken']);
const MEMBERS = new Set(['version', 'event', 'person', 'subject', 'email']);

/** What the hook knows: the answers a script set, the questions it was asked, and when it saw each nonce. */
export function createHook(secret) {
  return { secret, answers: new Map(), questions: [], nonces: new Map() };
}

/** The reasons (empty when it is good) that a question is not one of the contract, and its body when it is JSON. */
export function checkQuestion(hook, headers, body, nowSecs = Math.floor(Date.now() / 1000)) {
  const reasons = [];
  const timestamp = headers['signup-hook-timestamp'] ?? '';
  const nonce = headers['signup-hook-nonce'] ?? '';
  const signed = Buffer.concat([Buffer.from(`v1\n${timestamp}\n${nonce}\n`), body]);
  const expected = Buffer.from(`v1=${createHmac('sha256', hook.secret).update(signed).digest('hex')}`);
  const given = Buffer.from(headers['signup-hook-signature'] ?? '');
  const genuine = given.length === expected.length && timingSafeEqual(given, expected);
  if (!genuine) reasons.push('the signature is not that of the body');
  if (!/^[0-9]+$/.test(timestamp) || Math.abs(nowSecs - Number(timestamp)) > SKEW_SECS) reasons.push('the timestamp is not within 300 seconds');
  if (!/^[0-9a-f]{32}$/.test(nonce)) reasons.push('the nonce is not 32 lowercase hex characters');
  for (const [seen, at] of hook.nonces) if (nowSecs - at > SKEW_SECS) hook.nonces.delete(seen);
  if (hook.nonces.has(nonce)) reasons.push('the nonce was seen before');
  // Only a genuine question uses its nonce up.
  if (genuine) hook.nonces.set(nonce, nowSecs);
  let said;
  try {
    said = JSON.parse(body.toString());
  } catch {
    return { reasons: [...reasons, 'the body is not JSON'] };
  }
  if (said?.version !== 2 || said.event !== 'first_run') reasons.push('the body is not a version 2 first_run');
  if (typeof said?.person !== 'string' || said.person === '') reasons.push('the body names no person');
  const more = Object.keys(said ?? {}).filter((member) => !MEMBERS.has(member));
  if (more.length > 0) reasons.push(`the body says more than who the person is: ${more.join(', ')}`);
  return { reasons, said };
}

/** Answers a request for the hook: `{status, body}`, or nothing when the path is not one of its own. */
export function answerHook(hook, { method, path, query, headers, body }) {
  if (path === '/hooks/first-run' && method === 'POST') {
    const { reasons, said } = checkQuestion(hook, headers, body);
    const ok = reasons.length === 0;
    const answer = ok ? (hook.answers.get(said.person) ?? 'deny') : 'refused';
    hook.questions.push({ person: said?.person, ok, reasons, answer, body: said });
    if (hook.questions.length > MAX_QUESTIONS) hook.questions.shift();
    if (!ok) return { status: 401, body: { reasons } };
    if (answer === 'broken') return { status: 500, body: { error: 'broken, as the script asked' } };
    return { status: 200, body: answer === 'allow' ? { decision: 'allow' } : { decision: 'deny', reason: 'no_proof' } };
  }
  const person = /^\/__admin\/first-run\/answers\/([^/]{1,200})$/.exec(path)?.[1];
  if (person && method === 'PUT') {
    const { answer } = JSON.parse(body.toString());
    if (!ANSWERS.has(answer)) return { status: 400, body: { error: 'answer is allow, deny or broken' } };
    hook.answers.set(decodeURIComponent(person), answer);
    return { status: 200, body: { answer } };
  }
  if (path !== '/__admin/first-run') return undefined;
  if (method === 'GET') {
    const asked = query.get('person');
    return { status: 200, body: hook.questions.filter((q) => asked === null || q.person === asked) };
  }
  if (method === 'DELETE') {
    hook.questions.length = 0;
    hook.answers.clear();
    return { status: 200, body: {} };
  }
  return undefined;
}
