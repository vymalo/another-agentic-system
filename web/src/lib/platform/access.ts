import { platformGet } from "./client";
import type { Me } from "./types";

/*
 * `GET /v1/me`, read once per page load and shared by the account menu and the admin area. A read that failed
 * is tried again by the next caller.
 */

const isMe = (v: unknown): v is Me =>
  typeof v === "object" && v !== null && Array.isArray((v as Me).permissions);

let asking: Promise<Me> | undefined;

export function readMe(): Promise<Me> {
  asking ??= platformGet("/v1/me", isMe).then(
    ({ data }) => data,
    (error: unknown) => {
      asking = undefined;
      throw error;
    },
  );
  return asking;
}

/** Forgets what was read, for tests. */
export function resetPlatformMe() {
  asking = undefined;
}
