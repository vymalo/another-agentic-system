import { procedureOfPath } from "./rpc-front";
import { restCall, routeOf } from "./rpc-routes";

/*
 * Test support: what a request the app made says, in the words of the routes the procedures replaced (ADR 0124). The DOM tests
 * keep a log of the app's requests (`GET /api/threads/<id>/branches 200`) and answer some of them with a failure by that key;
 * the app now POSTs `/rpc/procedure.<name>` with the arguments in the body, so the key is read from the procedure's route and
 * its arguments (the table of `rpc-routes.ts`, read forwards). A request that is not a procedure's keeps its own method and path.
 */
/** The route a request stood for: its verb, its path, and the body it sent as text (the arguments' `body`, as the route had it). */
export type LegacyCall = { method: string; path: string; search: string; body: string };

export async function legacyCall(
  request: Request | undefined,
  method: string,
  pathname: string,
): Promise<LegacyCall> {
  const named = procedureOfPath(pathname);
  const route = named ? routeOf(named.name) : undefined;
  const text = request
    ? await request
        .clone()
        .text()
        .catch(() => "")
    : "";
  if (!request || !route) return { method, path: pathname, search: "", body: text };
  let args: Record<string, unknown> = {};
  try {
    args = text ? (JSON.parse(text) as Record<string, unknown>) : {};
  } catch {
    // a body that is not JSON names no arguments
  }
  const rest = restCall(route, args);
  const query = rest.query.toString();
  return {
    method: route.verb,
    path: rest.path,
    search: query ? `?${query}` : "",
    body: rest.body === undefined ? "" : JSON.stringify(rest.body),
  };
}

export async function routeKey(
  request: Request | undefined,
  method: string,
  pathname: string,
): Promise<string> {
  const call = await legacyCall(request, method, pathname);
  return `${call.method} ${call.path}`;
}
