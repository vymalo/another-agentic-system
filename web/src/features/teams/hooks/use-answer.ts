import { useCallback, useRef, useState } from "react";
import { api, problemCode, problemMessage } from "@/lib/api/client";
import { answerFailure } from "../lib/cards";

/*
 * The person's answer to a hand-off (`decideHandoff`) or a checkpoint (`decideCheckpoint`), docs/api/teams-v1.md and
 * docs/api/team-checkpoints-v1.md. An answer is sent once at a time; the card changes when the stream says the log did, never
 * when the call returns, so a refusal leaves the card as it was and says why in words. No word of a note is kept anywhere
 * but in the box it was typed in.
 */

export type HandoffAnswer =
  | { decision: "approve" }
  | { decision: "stop" }
  | { decision: "edit"; note: string }
  | { decision: "redirect"; to: string[] };

export type AnswerState = {
  /** An answer is on its way: the buttons wait. */
  pending: boolean;
  /** Why the last answer was refused, in words; null otherwise. */
  problem: string | null;
  /** The thread had moved on (409): what the card shows is about to change. */
  settled: boolean;
  handoff: (proposal: number, answer: HandoffAnswer) => Promise<boolean>;
  checkpoint: (checkpoint: number) => Promise<boolean>;
};

export function useAnswer(threadId: string | null | undefined): AnswerState {
  const [pending, setPending] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [settled, setSettled] = useState(false);
  const busy = useRef(false);

  const send = useCallback(
    async (
      call: () => Promise<{ error?: unknown; response: { ok: boolean; status: number } }>,
    ): Promise<boolean> => {
      if (busy.current) return false;
      busy.current = true;
      setPending(true);
      setProblem(null);
      try {
        const { error, response } = await call();
        if (response.ok) return true;
        const failure = answerFailure(
          response.status,
          problemCode(error),
          // a problem's own words never quote a note (the orchestrator says so), so they may be shown
          error ? problemMessage(error) : undefined,
        );
        setProblem(failure.message);
        setSettled(failure.settled);
        return false;
      } catch (e) {
        setProblem(problemMessage(e));
        return false;
      } finally {
        busy.current = false;
        setPending(false);
      }
    },
    [],
  );

  const handoff = useCallback(
    (proposal: number, answer: HandoffAnswer) => {
      if (!threadId) return Promise.resolve(false);
      return send(() =>
        api.decideHandoff({
          threadId,
          proposal,
          body:
            answer.decision === "edit"
              ? { decision: "edit", note: answer.note }
              : answer.decision === "redirect"
                ? { decision: "redirect", to: answer.to }
                : { decision: answer.decision },
        }),
      );
    },
    [threadId, send],
  );

  const checkpoint = useCallback(
    (number: number) => {
      if (!threadId) return Promise.resolve(false);
      return send(() =>
        api.decideCheckpoint({ threadId, checkpoint: number, body: { decision: "continue" } }),
      );
    },
    [threadId, send],
  );

  return { pending, problem, settled, handoff, checkpoint };
}
