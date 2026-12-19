import { authenticatedFetch, readerFetch } from "@/lib/auth/fetch";
import { chatClient, publicClient } from "./rpc";
import { withSessionHint } from "./session-hint";
import { withSessionRefresh } from "./session-refresh";

/**
 * The chat API (ADR 0125): `POST /rpc/procedure.<name>` on the page's own origin, through the clients generated from
 * `orchestrator/schema/chat.cstack` (`rpc.ts` says how a call answers). A 401 is a session that has ended: the call
 * refreshes it and goes again, or waits for the person to sign in again, when the deployment has an edge to sign in at
 * (session-refresh.ts); without one it is the 401 itself.
 */
const signed = withSessionHint(withSessionRefresh((request) => authenticatedFetch(request)));
const app = chatClient(signed);
export const api = app.calls;
/** The frames of the `@stream` procedures (`runAgent`, the connects) of the signed-in app. */
export const apiFrames = app.frames;

/**
 * The files of the signed-in app (ADR 0133): the export, a thread's kept files, a file of a thread shared with a signed-in
 * reader and a person's own files, each a stream of `FileFrame` through the same session and the same DPoP proofs as every
 * call. A file is never a link: no element of a page can ask for one (`lib/file-access.ts` reads it into an object URL).
 */
export const apiFiles = app.files;

/** A person's file into a thread (`uploadAttachment`, docs/api/attachments.md): CBOR, through the same session. */
export const apiUpload = app.upload;

/**
 * The client of a shared page (ADR 0040): the same API, and a 401 is **not** sent to sign in. A reader who is not signed in
 * is first tried as a public reader, and only when the link is not public is the browser sent to sign in
 * (`features/sharing/lib/resolve.ts`). In browser mode its signed-in route carries DPoP like `api`, but only for a reader
 * who has a stored session; the public routes carry nothing and open nothing (ADR 0054).
 */
// the signed-in route is sent with a token only when one is stored; the public routes never carry one
export const readerApi = chatClient((request) => readerFetch(request)).calls;

/** The operations with no sign-in (`/public/rpc/...`): the sign-in configuration and a public share link. */
const publicApp = publicClient((request) => readerFetch(request));
export const publicApi = publicApp.calls;
/** The file of a public share link (`readPublicSharedArtifact`), which carries no token. */
export const publicFiles = publicApp.files;

/** The machine code of a problem (the old problem's `code`, as the contract names it), when it is text. */
export function problemCode(error: unknown): string | undefined {
  if (error && typeof error === "object") {
    const { code } = error as { code?: unknown };
    if (typeof code === "string" && code !== "") return code;
  }
  return undefined;
}

/** Best-effort human message from a problem (`ApiProblem`) or anything else. */
export function problemMessage(error: unknown): string {
  if (error && typeof error === "object") {
    const e = error as { detail?: unknown; title?: unknown };
    if (typeof e.detail === "string" && e.detail) return e.detail;
    if (typeof e.title === "string" && e.title) return e.title;
  }
  if (error instanceof Error && error.message) return error.message;
  return "Something went wrong. Try again.";
}
