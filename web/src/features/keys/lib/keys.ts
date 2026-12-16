/*
 * The words of the keys page: how long the roles a following key reads may go unrefreshed, and what a key does with
 * the person's roles. The limit is `auth.followRoles.maxAgeHours` of the orchestrator, served in `listMyApiKeys`
 * (`followRolesMaxAgeHours`); a deployment that keeps no roles serves none, and then no key can follow.
 */

export const KEYS_LABEL = "My API keys";

/** A limit of hours in the unit a person reads: whole days from 24 hours up when it is a whole number of them. */
export function limitWords(hours: number): string {
  if (hours >= 24 && hours % 24 === 0) {
    const days = hours / 24;
    return days === 1 ? "1 day" : `${days} days`;
  }
  return hours === 1 ? "1 hour" : `${hours} hours`;
}

/**
 * What a key that follows its maker's roles needs, in words: the maker must be seen signed in within the limit. With no
 * known limit (an older orchestrator), the sentence names none rather than a made-up number.
 */
export function followNeeds(hours: number | undefined): string {
  return hours === undefined
    ? "If this app has not seen you signed in for a while, the key stops working until you sign in again."
    : `If this app has not seen you signed in for ${limitWords(hours)}, the key stops working until you sign in again.`;
}

/** The end date of a key, as the day it ends (the API's RFC 3339 text cut to the date). */
export const endDay = (expiresAt: string): string => expiresAt.slice(0, 10);

/** Whether a key has ended already at `now` (the API keeps an ended key listed until it is cleaned up). */
export const hasEnded = (expiresAt: string, now: number = Date.now()): boolean => {
  const at = Date.parse(expiresAt);
  return Number.isFinite(at) && at <= now;
};
