/**
 * A temporary chat (docs/api/temporary-chat-v1.md): the words every screen uses for it, so the switch, the mark in
 * the list and the chip in the header say the same thing. The orchestrator erases the thread 24 hours after its last
 * activity and keeps the usage; the web only offers the switch and draws the mark.
 */
export const TEMPORARY_LABEL = "Temporary chat";

/** What a person needs to know before they turn it on, and what a thread that is one says. */
export const TEMPORARY_EXPLAINED =
  "Erased 24 hours after its last message. Your usage is kept, and memory stays off in it.";

/** Whether a thread, as the API read it, is a temporary chat (the member is absent when it is not). */
export function isTemporary(
  thread: { temporary?: boolean | undefined } | null | undefined,
): boolean {
  return thread?.temporary === true;
}
