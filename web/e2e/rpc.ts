import type { APIRequestContext, APIResponse } from "@playwright/test";
import { overRpc } from "../mock/rpc-client";

/*
 * The chat API is CrateStack RPC (ADR 0124): `POST /rpc/procedure.<name>` with the arguments as the JSON body. The specs call
 * it two ways.
 *
 * - `rest` is `fetch` for the words the routes had (`GET /api/threads/{id}`, `POST /agui/agents/{id}`): each such call is sent
 *   as its procedure (the table of `mock/rpc-routes.ts`) and answered as the route did (a problem for a refusal, SSE for a
 *   stream). A success is 200 whatever it was (201, 202 and 204 are gone). Anything that is not a procedure (`/__mock/...`, the
 *   export, a download) is sent as it is.
 * - `call` is Playwright's `request` of a procedure by name, for a spec that goes through the page's own origin.
 *
 * A stream answers one JSON array of frames (`{ kind, id, seq, event }`) when asked for JSON: the whole sequence, at its end.
 */
export const rest = overRpc();

/** `POST /rpc/procedure.<name>` with `args`, asking for JSON. */
export function call(
  request: APIRequestContext,
  name: string,
  args: Record<string, unknown> = {},
  options: { public?: boolean; headers?: Record<string, string> } = {},
): Promise<APIResponse> {
  return request.post(`${options.public ? "/public" : ""}/rpc/procedure.${name}`, {
    headers: { Accept: "application/json", ...options.headers },
    data: args,
  });
}
