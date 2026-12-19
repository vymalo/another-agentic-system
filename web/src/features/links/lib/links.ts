/*
 * The words and the small rules of the linked-accounts page (ADR 0064). The page the browser comes back to is this one:
 * the deployment lists `<origin>/links` as a redirect address, and GitHub sends the person here with `code` and `state`.
 */

export const LINKS_LABEL = "Linked accounts";

/** The address the browser comes back to: this page, without a query (a redirect address has none). */
export const redirectUri = (origin: string): string => `${origin}/links`;

export type Callback =
  | { kind: "code"; code: string; state: string }
  | { kind: "denied" }
  | { kind: "broken" };

/** What GitHub sent the browser back with, or null when this is an ordinary visit. */
export function readCallback(search: string): Callback | null {
  const params = new URLSearchParams(search);
  const state = params.get("state");
  const code = params.get("code");
  if (state === null && code === null && params.get("error") === null) return null;
  if (params.get("error") === "access_denied") return { kind: "denied" };
  if (state && code) return { kind: "code", code, state };
  return { kind: "broken" };
}

/** The day a link was made (the API's RFC 3339 text cut to the date). */
export const linkedDay = (linkedAt: string): string => linkedAt.slice(0, 10);

/** What a refusal of the flow says, by its code; the server's own words when the code is not one the page knows. */
export function refusalWords(code: string | undefined, fallback: string): string {
  switch (code) {
    case "unknown_flow":
      return "That authorization has ended or was already used. Start again.";
    case "account_taken":
      return "That GitHub account is linked to another person here.";
    case "authorization_refused":
      return "GitHub refused the authorization.";
    case "no_refresh_token":
      return "GitHub gave a token that does not expire, which this app cannot keep safely. Turn on token expiry for the app, then start again.";
    case "rate_limited":
      return "Too many attempts. Try again in a minute.";
    default:
      return fallback;
  }
}
