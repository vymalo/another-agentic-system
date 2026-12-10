import { type FileRead, readFile } from "@/features/chat/lib/file-access";
import { markdownFilename, threadToMarkdown } from "@/features/chat/lib/thread-markdown";
import { apiFiles } from "@/lib/api/client";
import type { ThreadExport } from "@/lib/api/types";

export type ThreadExportFile = { blob: Blob; filename: string };

/**
 * The name the server gave the file (`Content-Disposition: attachment; filename="thread-<id>.json"`),
 * else `thread-<id>.json`. Only a plain file name is taken from the header: anything with a path or
 * odd characters in it is ignored, because the browser would otherwise save what the server said.
 */
export function exportFilename(threadId: string, disposition: string | null): string {
  const named = disposition ? /filename="([A-Za-z0-9._-]{1,200})"/.exec(disposition)?.[1] : null;
  return named && !named.startsWith(".") ? named : `thread-${threadId}.json`;
}

/**
 * The commit this web build was made from (`NEXT_PUBLIC_BUILD_REVISION`, which the image build sets and Next
 * inlines), or `undefined` for a build that was given none. It is what the file says about the web that saved it
 * (ADR 0053): the file is assembled by the server, so the revision goes with the request, as a header.
 */
export function webRevision(): string | undefined {
  const revision = process.env.NEXT_PUBLIC_BUILD_REVISION?.trim();
  return revision ? revision : undefined;
}

/**
 * The export, read through the app's session and DPoP proofs like every other call of the app (`exportThread`, ADR
 * 0133): it asks as `revision` says the web is, and answers the file or throws an `Error` with the words of the server's
 * refusal.
 */
async function readExport(threadId: string): Promise<FileRead> {
  const revision = webRevision();
  return readFile(
    apiFiles("exportThread", { threadId, ...(revision ? { webRevision: revision } : {}) }),
  );
}

/**
 * The export through the API client, like every other call of the app: the
 * whole thread (messages, agent statuses, artifacts, check, CI and verifier cards, reworks, the
 * job, and the builds that made it) as one JSON document. Throws an `Error` with a readable message when the server refuses.
 */
export async function fetchThreadExport(threadId: string): Promise<ThreadExportFile> {
  const { blob, contentDisposition } = await readExport(threadId);
  return { blob, filename: exportFilename(threadId, contentDisposition ?? null) };
}

/** How long the object URL of a download stays valid. */
export const REVOKE_AFTER_MS = 40_000;

/** Hands `file` to the browser as a download. */
export function saveFile({ blob, filename }: ThreadExportFile): void {
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.rel = "noopener";
  link.hidden = true;
  document.body.append(link);
  link.click();
  link.remove();
  // The click only starts the download: Firefox and Safari abort a large one whose object URL is
  // revoked too early, so it lives as long as FileSaver.js keeps it (40 s).
  setTimeout(() => URL.revokeObjectURL(url), REVOKE_AFTER_MS);
}

/**
 * **Export Markdown**: the same `exportThread` as Export JSON, read as a document and written as the Markdown
 * of docs/api/thread-markdown-v1.md (`threadToMarkdown`, pure): no other request, and nothing in the file the JSON does not hold.
 */
export async function fetchThreadMarkdown(threadId: string): Promise<ThreadExportFile> {
  const data = JSON.parse(await (await readExport(threadId)).blob.text()) as ThreadExport;
  return {
    blob: new Blob([threadToMarkdown(data)], { type: "text/markdown;charset=utf-8" }),
    filename: markdownFilename(threadId),
  };
}
