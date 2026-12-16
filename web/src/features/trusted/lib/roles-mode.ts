/*
 * The two ways an API key may hold the maker's roles (`createApiKey`'s `roles`, docs/api/api-keys.md#the-roles-of-a-key),
 * in the words a person chooses by. The default is `snapshot`: it is what a key has always done, so a person who says
 * nothing gets no surprise. Only the person chooses: the agent's hints never carry it.
 */

/** The `roles` member of `createApiKey`. */
export type ApiKeyRolesMode = "snapshot" | "follow";

export const DEFAULT_ROLES_MODE: ApiKeyRolesMode = "snapshot";

export const ROLES_CHOICES: ReadonlyArray<{
  mode: ApiKeyRolesMode;
  label: string;
  help: string;
}> = [
  {
    mode: "snapshot",
    label: "The roles you hold today",
    help: "The key keeps your roles as they are now. If you lose a role later, the key still has it until it ends or you revoke it.",
  },
  {
    mode: "follow",
    label: "The roles you hold each time it is used",
    help: "The key uses your roles as they are at each use. If you lose a role, the key loses it too. If this app has not seen you signed in for a while, the key stops working until you sign in again.",
  },
];

/** A key's mode in a few words, for a list; an unknown mode is said as it is. */
export function rolesModeWords(mode: string): string {
  if (mode === "snapshot") return "Keeps your roles from when it was made";
  if (mode === "follow") return "Follows your roles";
  return mode;
}

/** The words for a refusal of `createApiKey` that the card can say better than the server's detail, or null. */
export function createRefusalWords(code: string | undefined): string | null {
  if (code === "follow_roles_unavailable") {
    return "This deployment cannot follow your roles. Choose the roles you hold today.";
  }
  return null;
}
