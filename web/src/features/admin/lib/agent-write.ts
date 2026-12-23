import { PlatformError } from "@/lib/platform/client";
import type { AgentDetail } from "@/lib/platform/types";
import { same } from "../edit/form";

/*
 * An agent's `ETag` moves when the operator writes its status, so a `412` is not always a person's edit. The
 * Platform API's contract: read again, and retry only if the form is what you read.
 */

/** What a person's page is built from: the status is not part of it. */
export type SeenAgent = Pick<AgentDetail, "representation" | "managedBy" | "deleting">;

/** How many times one press may send its write. */
const TRIES = 3;

const unchanged = (now: SeenAgent, seen: SeenAgent) =>
  now.managedBy === seen.managedBy &&
  now.deleting === seen.deleting &&
  same(now.representation, seen.representation);

/**
 * Sends `write` on `etag`. A `stale` refusal is followed by a read, and the same write goes on the new tag only
 * while the agent is what `seen` was. Anything else (a difference, a read that fails, no `seen`) leaves the
 * refusal to the caller, and nothing more is written.
 */
export async function writeAgent<T>(
  write: (etag: string) => Promise<T>,
  read: () => Promise<{ data: AgentDetail; etag: string | null }>,
  etag: string,
  seen: SeenAgent | undefined,
): Promise<T> {
  let tag = etag;
  for (let tries = 1; ; tries += 1) {
    try {
      return await write(tag);
    } catch (error) {
      const stale = error instanceof PlatformError && error.slug === "stale";
      if (!stale || !seen || tries === TRIES) throw error;
      const now = await read().catch(() => null);
      if (!now?.etag || !unchanged(now.data, seen)) throw error;
      tag = now.etag;
    }
  }
}
