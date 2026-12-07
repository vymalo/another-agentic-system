/** The id of a file of a thread (`file-refs/v1`): `file-<thread>-<sha256>`. */
export const fileIdOf = (threadId: string, sha256: string): string => `file-${threadId}-${sha256}`;

/** Whether a media type is one a `file` question allows: the type itself, or its family (`image/*`). */
export function matchesType(mediaType: string | undefined, allowed: readonly string[]): boolean {
  if (!mediaType) return false;
  const type = mediaType.toLowerCase();
  return allowed.some((a) => {
    const want = a.toLowerCase();
    return want.endsWith("/*") ? type.startsWith(want.slice(0, -1)) : type === want;
  });
}
