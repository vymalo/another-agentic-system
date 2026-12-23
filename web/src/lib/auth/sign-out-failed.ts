/*
 * Whether the last sign-out could not clear what this browser keeps (IndexedDB refused). The controls that sign
 * out read it to say so and to be pressable again; the next attempt clears it.
 */

/** The words, one place: every control that signs out says these. */
export const SIGN_OUT_FAILED =
  "Could not clear the sign-in data kept in this browser. Try again, or clear this site's data in the browser's settings.";

let failed = false;
const listeners = new Set<() => void>();

export const signOutFailed = (): boolean => failed;

export function setSignOutFailed(next: boolean) {
  failed = next;
  for (const listener of [...listeners]) listener();
}

export function subscribeSignOutFailed(listener: () => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}
