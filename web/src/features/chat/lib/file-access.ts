import { apiFiles, publicFiles } from "@/lib/api/client";
import type { FileFrame } from "@/lib/api/rpc";

/*
 * How a kept file's bytes reach the page (ADR 0133, which amends ADR 0054 decision 9). A file is a procedure of the
 * API (`readArtifact`, `readSharedArtifact`, `readPublicSharedArtifact`), a POST that answers a stream of frames, so no
 * element of a page can ask for it: not an `<img src>`, not a download link. The page **reads** the file, with the
 * session's token and DPoP proof like every other call, and shows an object URL, revoked when its component goes. A
 * `blob:` URL has the page's origin and none of the server's headers, so it is only ever an image's, a video's or a
 * sound's `src`, or a download's `href`, never a page to navigate to: "open" shows an image inside the app, and
 * downloads anything else. The type of a file is the one the server says is safe (`application/octet-stream` for
 * anything that could run in a browser), kept on the blob.
 *
 * The `href` of a file in the log (`/api/threads/<thread>/artifacts/<sha256>`, and the link's own for a reader) is a
 * **reference**, written in the events before this change and still written: it names the file, it is not served.
 */

/** Which procedure reads a file: the owner's, a signed-in reader's through a link, or anybody's through a public link. */
export type FileRef =
  | { source: "thread"; threadId: string; sha256: string }
  | { source: "shared"; token: string; sha256: string }
  | { source: "public"; token: string; sha256: string };

const REFERENCE =
  /^\/api\/(threads|shared|public\/shared)\/([A-Za-z0-9_-]{1,64})\/artifacts\/([0-9a-f]{64})$/;

/** The file a reference (`href`) names, or `undefined` for anything else. */
export function fileRefOf(href: string): FileRef | undefined {
  const m = REFERENCE.exec(href);
  if (!m) return undefined;
  const [, kind, id = "", sha256 = ""] = m;
  if (kind === "threads") return { source: "thread", threadId: id, sha256 };
  if (kind === "shared") return { source: "shared", token: id, sha256 };
  return { source: "public", token: id, sha256 };
}

/** A file of a public share link carries no token: it is read with none. */
export const isPublicFile = (href: string): boolean => fileRefOf(href)?.source === "public";

/** What a read gives: the pieces so far, and what the head said. */
export type FileHead = { mediaType: string | undefined };

/** The frames of a file, as the procedure of its reference answers them. */
export function framesOfFile(
  ref: FileRef,
  download: boolean,
  signal?: AbortSignal,
): AsyncGenerator<FileFrame> {
  const options = signal ? { signal } : {};
  switch (ref.source) {
    case "thread":
      return apiFiles(
        "readArtifact",
        { threadId: ref.threadId, sha256: ref.sha256, download },
        options,
      );
    case "shared":
      return apiFiles(
        "readSharedArtifact",
        { token: ref.token, sha256: ref.sha256, download },
        options,
      );
    case "public":
      return publicFiles(
        "readPublicSharedArtifact",
        { token: ref.token, sha256: ref.sha256, download },
        options,
      );
  }
}

/** The bytes of a `data` frame, whatever the wire made of them. */
const piece = (frame: FileFrame): Uint8Array =>
  frame.data instanceof Uint8Array ? frame.data : Uint8Array.from(frame.data ?? []);

/** A file read to its end: its bytes (typed as the head says) and the `Content-Disposition` the head carried. */
export type FileRead = { blob: Blob; contentDisposition: string | undefined };

/**
 * The file as a blob, read to its end. A `redirect` (a deployment that sends files from the bucket,
 * `artifacts.s3.downloads: redirect`) is read from the presigned URL, which the bucket must let the page's origin
 * read (CORS). Throws when the API refuses or the stream breaks off: a prefix is never taken for the file.
 */
export async function readFile(
  frames: AsyncIterable<FileFrame>,
  signal?: AbortSignal,
): Promise<FileRead> {
  const pieces: Uint8Array<ArrayBuffer>[] = [];
  let type: string | undefined;
  let contentDisposition: string | undefined;
  for await (const frame of frames) {
    if (frame.kind === "redirect") {
      if (!frame.location) throw new Error("the file could not be read (a redirect to nowhere)");
      const res = await fetch(frame.location, {
        credentials: "omit",
        referrerPolicy: "no-referrer",
        ...(signal ? { signal } : {}),
      });
      if (!res.ok) {
        void res.body?.cancel();
        throw new Error(`the file could not be read (${res.status})`);
      }
      return {
        blob: await res.blob(),
        contentDisposition: res.headers.get("content-disposition") ?? undefined,
      };
    }
    if (frame.kind === "head") {
      type = frame.mediaType ?? undefined;
      contentDisposition = frame.contentDisposition ?? undefined;
    } else pieces.push(Uint8Array.from(piece(frame)));
  }
  return { blob: new Blob(pieces, type ? { type } : {}), contentDisposition };
}

/** The file's bytes through the signed-in session; throws when the API does not answer the file. */
export async function fetchFileBlob(
  href: string,
  options: { download?: boolean; signal?: AbortSignal } = {},
): Promise<Blob> {
  const ref = fileRefOf(href);
  if (!ref) throw new Error("the file could not be read (not a file of this API)");
  const { blob } = await readFile(
    framesOfFile(ref, options.download ?? false, options.signal),
    options.signal,
  );
  return blob;
}

/** Saves bytes under a name, through an object URL that is revoked at once: a download, not a navigation. */
export function saveBlob(blob: Blob, filename: string) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.rel = "noopener";
  link.hidden = true;
  document.body.append(link);
  link.click();
  link.remove();
  // the download has started by the time the task ends
  setTimeout(() => URL.revokeObjectURL(url), 0);
}
