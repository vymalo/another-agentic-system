import { useAui } from "@assistant-ui/react";
import { useAgUiSteerAway } from "@assistant-ui/react-ag-ui";
import { type Dispatch, useCallback } from "react";
import { SendError } from "@/features/chat/lib/agui/thread-agent";
import type { AnswerPayload, SkipPayload } from "@/features/chat/lib/questions/answers";
import type { StepperAction } from "@/features/chat/lib/questions/stepper";

/**
 * Sends the answer to the set the thread waits on: a run that `resume`s the interrupt with `{askId, answers}` (or
 * `{askId, skipped: true}` for Not now), as the box does for the words of a wait with no set. The words are what the
 * person's message says in the thread. A refusal of the answer (422, `{code, question?, detail}`) goes back to the stepper,
 * which shows it on the question it names, and the set is open again; any other refusal is the page's to say
 * (`onSendFailed`).
 *
 * `ids` are the interrupts open: the first is answered, the others (there is never one in practice) are cancelled, as the
 * box does.
 */
export function useSendAnswers(
  ids: readonly string[],
  dispatch: Dispatch<StepperAction>,
  onSent: () => void,
) {
  const aui = useAui();
  const steerAway = useAgUiSteerAway();
  return useCallback(
    async (payload: AnswerPayload | SkipPayload, words: string) => {
      dispatch({ type: "sending", on: true });
      // the runtime takes the interrupts off the transcript when it starts the run, and a refused answer leaves the set waiting:
      // what the thread held before is put back, so that the person can send again
      const before = aui.thread().getState().messages;
      try {
        await steerAway(
          { role: "user", content: [{ type: "text", text: words }] },
          ids.map((interruptId, n) =>
            n === 0
              ? { interruptId, status: "resolved" as const, payload }
              : { interruptId, status: "cancelled" as const },
          ),
        );
        onSent();
      } catch (e) {
        if (e instanceof SendError && e.status === 422) {
          aui.thread().reset(before);
          dispatch({
            type: "refused",
            ...(e.question ? { question: e.question } : {}),
            detail: e.message,
          });
        } else {
          dispatch({ type: "sending", on: false });
        }
      }
    },
    [aui, steerAway, ids, dispatch, onSent],
  );
}
