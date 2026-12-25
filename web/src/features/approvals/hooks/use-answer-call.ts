import { useCallback, useRef, useState } from "react";
import { api, problemCode, problemMessage } from "@/lib/api/client";
import { callAnswerFailure } from "../lib/held-call";

export type CallAnswer = {
  /** An answer is on its way: the buttons wait. */
  pending: boolean;
  /** Why the last answer was refused, in words; null otherwise. */
  problem: string | null;
  /** Answers the call by its id. True when it waits no more: answered now, or already. */
  send: (callId: string, decision: "allow" | "refuse") => Promise<boolean>;
};

/**
 * The person's Allow or Cancel for a held tool call (`answerApproval`, docs/api/approvals-v1.md). One answer at a time; the card goes
 * when the stream says the log took the answer, never when the call returns.
 */
export function useAnswerCall(threadId: string | null | undefined): CallAnswer {
  const [pending, setPending] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const busy = useRef(false);
  const send = useCallback(
    async (callId: string, decision: "allow" | "refuse"): Promise<boolean> => {
      if (busy.current || !threadId) return false;
      busy.current = true;
      setPending(true);
      setProblem(null);
      try {
        const { error, response } = await api.answerApproval({
          threadId,
          callId,
          body: { decision },
        });
        if (response.ok) return true;
        const failure = callAnswerFailure(
          response.status,
          problemCode(error),
          error ? problemMessage(error) : undefined,
        );
        setProblem(failure.message);
        return failure.settled;
      } catch (e) {
        setProblem(problemMessage(e));
        return false;
      } finally {
        busy.current = false;
        setPending(false);
      }
    },
    [threadId],
  );
  return { pending, problem, send };
}
