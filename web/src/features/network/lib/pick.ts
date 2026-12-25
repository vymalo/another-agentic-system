import { type NetworkTier, parseNetworkTier } from "./network-tier";

/**
 * The network pick of a thread, kept in the browser (ADR 0062): a per-person convenience, never the
 * orchestrator's (it stores nothing between messages, and the tier is sent with each one). Every read and
 * write is guarded: storage can be blocked, full or absent (a private window, a preview), and the chip works
 * without it.
 */
const PREFIX = "vymalo.networkTier:";

const keyOf = (threadId: string) => `${PREFIX}${threadId}`;

/** The tier remembered for the thread, if it is one of the three words. */
export function readPick(threadId: string): NetworkTier | undefined {
  try {
    return parseNetworkTier(window.localStorage.getItem(keyOf(threadId)));
  } catch {
    return undefined;
  }
}

/** Remembers the pick of the thread, or forgets it (`undefined`). */
export function writePick(threadId: string, tier: NetworkTier | undefined): void {
  try {
    if (tier === undefined) window.localStorage.removeItem(keyOf(threadId));
    else window.localStorage.setItem(keyOf(threadId), tier);
  } catch {
    // not remembered: the pick still holds for this page
  }
}
