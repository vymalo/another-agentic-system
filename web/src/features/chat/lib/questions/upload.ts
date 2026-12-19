import { matchesType } from "./files";

/** The most bytes of one upload: the server's hard ceiling (docs/api/attachments/request.md). It may lower it, never raise it. */
export const MAX_UPLOAD_BYTES = 10 * 1024 * 1024;

/** Whether a number of bytes reads as MiB: "10 MiB". */
const mib = (bytes: number): string => `${Math.round((bytes / (1024 * 1024)) * 10) / 10} MiB`;

/**
 * What is wrong with a file before it is sent, in a sentence for the person, or nothing. The server checks again, so this only
 * spares the upload: the size, an empty file, and the type the browser declares (an empty one is left to the server, which
 * reads the type from the bytes).
 */
export function uploadProblem(
  file: { size: number; type: string },
  mediaTypes: readonly string[],
): string | undefined {
  if (file.size === 0) return "That file is empty, so it cannot be attached.";
  if (file.size > MAX_UPLOAD_BYTES) {
    return `That file is ${mib(file.size)}. The most one file can be is ${mib(MAX_UPLOAD_BYTES)}.`;
  }
  if (file.type !== "" && !matchesType(file.type, mediaTypes)) {
    return `This question asks for ${mediaTypes.join(", ")}, not ${file.type}.`;
  }
  return undefined;
}

/** The refusals of the route (docs/api/attachments/refusals.md), in words for the person; any other is the server's own words. */
export function uploadRefusal(code: string | undefined, detail: string): string {
  switch (code) {
    case "too_large":
      return `The file is over the limit of ${mib(MAX_UPLOAD_BYTES)}, so nothing was kept.`;
    case "empty_body":
      return "That file is empty, so it cannot be attached.";
    case "forbidden":
      return "You may not add files to this thread.";
    case "attachments_unavailable":
      return "This deployment keeps no uploaded files.";
    default:
      return detail;
  }
}
