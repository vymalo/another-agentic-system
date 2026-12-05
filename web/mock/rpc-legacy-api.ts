import { routeOf } from "./rpc-routes";

/*
 * Test support: the app's `api` (`src/lib/api/client.ts`, one method for each procedure) as a test that mocks the module wrote
 * it before ADR 0125, with a `GET`, `POST`, `PATCH`, `PUT` and `DELETE` that are given the route's template and its parameters
 * (`client.GET("/api/threads/{threadId}", { params: { path: { threadId } } })`). A call of a procedure is turned into that call
 * of the verb of its route (the table of `rpc-routes.ts`), so a test keeps asserting which operation is asked for and with
 * what, and answers it as it always did (`{ data, error, response }`).
 */
type Verb = "GET" | "POST" | "PUT" | "PATCH" | "DELETE";
/** What a test hands in: a function for each verb it expects (`options` is whatever its own type says). */
export type LegacyClient = Partial<Record<Verb, (path: string, ...rest: never[]) => unknown>>;

export function legacyApi(client: LegacyClient) {
  return new Proxy(
    {},
    {
      get(_target, name) {
        const route = typeof name === "string" ? routeOf(name) : undefined;
        if (!route) return undefined;
        return (args: Record<string, unknown> = {}, extra: Record<string, unknown> = {}) => {
          const path: Record<string, unknown> = {};
          for (const m of route.path.matchAll(/\{(\w+)\}/g)) path[m[1] ?? ""] = args[m[1] ?? ""];
          const query: Record<string, unknown> = {};
          for (const q of route.query) if (args[q] !== undefined) query[q] = args[q];
          const header: Record<string, unknown> = {};
          for (const [arg, name] of route.headers)
            if (args[arg] !== undefined) header[name] = args[arg];
          const params = {
            ...(Object.keys(path).length > 0 ? { path } : {}),
            ...(Object.keys(query).length > 0 ? { query } : {}),
            ...(Object.keys(header).length > 0 ? { header } : {}),
          };
          const options = {
            ...(Object.keys(params).length > 0 ? { params } : {}),
            ...(args.body !== undefined ? { body: args.body } : {}),
            ...extra,
          };
          const send = client[route.verb] as
            | ((path: string, options?: unknown) => unknown)
            | undefined;
          if (!send) throw new TypeError(`the test's client has no ${route.verb}`);
          return Object.keys(options).length > 0 ? send(route.path, options) : send(route.path);
        };
      },
    },
  );
}
