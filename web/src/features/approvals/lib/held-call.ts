/*
 * A tool call an agent holds for the person's yes (approvals/v1, docs/api/approvals-v1.md), read from what the stream carries:
 * `CUSTOM` `vymalo.approval` says it, and `vymalo.approvalAnswered` ends its wait. Every text of it is the agent's: drawn as text,
 * never as markup, a link or something to run.
 */

export const APPROVAL_EVENT = "vymalo.approval";
export const APPROVAL_ANSWERED_EVENT = "vymalo.approvalAnswered";

/** The most of the arguments the card draws: the orchestrator's own bound is 16 KiB of JSON, which indenting makes longer. */
const MAX_SHOWN = 64 * 1024;

export type HeldCall = {
  /** What the answer names. */
  callId: string;
  tool: string;
  question: string;
  /** What the call runs with, as indented JSON; absent when the ask carries none. */
  shown?: string;
  /** All of what runs can be read on the card: without it the call is never allowed here. */
  whole: boolean;
  /** The interrupt that is this call's wait, once a run ended on it. */
  interruptId?: string;
};

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);
const name = (v: unknown): string | undefined =>
  typeof v === "string" && v.trim() !== "" && v.length <= 128 ? v : undefined;

/** The ask, or null when it names no call or no tool. One that does not say its arguments are uncut is read as cut. */
export function parseHeldCall(v: unknown): HeldCall | null {
  if (!isRecord(v)) return null;
  const callId = name(v.callId);
  const tool = name(v.tool);
  if (callId === undefined || tool === undefined) return null;
  const text = isRecord(v.arguments) ? JSON.stringify(v.arguments, null, 2) : undefined;
  const shown = text !== undefined && text.length <= MAX_SHOWN ? text : undefined;
  return {
    callId,
    tool,
    question: typeof v.question === "string" ? v.question : "",
    ...(shown !== undefined ? { shown } : {}),
    whole: v.argumentsCut === false && shown !== undefined,
  };
}

/**
 * The held call after a run ended with `outcome`. It waits on while the run ends on its interrupt: a run of nothing but a new title
 * says that interrupt again, and not the call. Any other end is past the call.
 */
export function stillHeld(call: HeldCall | null, outcome: unknown): HeldCall | null {
  if (!call || !isRecord(outcome) || outcome.type !== "interrupt") return null;
  const interrupts = Array.isArray(outcome.interrupts) ? outcome.interrupts : [];
  const wait = interrupts.find((i) => isRecord(i) && i.reason === "input_required");
  if (!wait || typeof wait.id !== "string") return null;
  if (call.interruptId === undefined) return { ...call, interruptId: wait.id };
  return call.interruptId === wait.id ? call : null;
}

/** What a refusal of an answer says, in words, and whether the call waits no more. */
export function callAnswerFailure(
  status: number,
  code: string | undefined,
  detail?: string,
): { message: string; settled: boolean } {
  if (code === "approval_answered")
    return { message: "This was already answered on another device.", settled: true };
  if (code === "approval_not_waiting")
    return { message: "The agent does not wait for this any more.", settled: true };
  if (status === 401)
    return { message: "You are signed out. Sign in again, then try again.", settled: false };
  if (status === 404) return { message: "This thread is not yours to answer in.", settled: false };
  return { message: detail ?? "The answer was not sent. Try again in a moment.", settled: false };
}
