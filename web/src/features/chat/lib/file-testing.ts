import type { FileFrame } from "@/lib/api/rpc";

/** Test support: the frames a file procedure answers (ADR 0133): a head, then the bytes in pieces of at most `piece`. */
export async function* fileFrames(
  bytes: Uint8Array | string,
  options: { mediaType?: string; contentDisposition?: string; piece?: number } = {},
): AsyncGenerator<FileFrame> {
  const data = typeof bytes === "string" ? new TextEncoder().encode(bytes) : bytes;
  yield {
    kind: "head",
    mediaType: options.mediaType ?? "application/octet-stream",
    contentDisposition: options.contentDisposition ?? null,
    cacheControl: "private, no-store",
    etag: null,
    size: data.length,
    location: null,
    data: null,
  };
  const piece = options.piece ?? 256 * 1024;
  for (let at = 0; at < data.length; at += piece) {
    yield { kind: "data", data: data.slice(at, at + piece) } as FileFrame;
  }
}

/** The answer of a file procedure that is refused before the file opens, as the `@stream` runtime throws it. */
// biome-ignore lint/correctness/useYield: a refusal is the first and only item
export async function* refusedFile(message: string): AsyncGenerator<FileFrame> {
  throw new Error(message);
}

/** A redirect to a presigned URL (`artifacts.s3.downloads: redirect`). */
export async function* redirectedFile(location: string): AsyncGenerator<FileFrame> {
  yield { kind: "redirect", location, cacheControl: "private, no-store" } as FileFrame;
}
