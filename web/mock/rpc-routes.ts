/*
 * The procedures of the chat API and the HTTP request each stood for before ADR 0125: the verb and path of the handler
 * (`{name}` is the argument of that name), which arguments are query parameters, which are headers, and whether the argument
 * `body` is the JSON body. It is the table of the orchestrator's forwarder (`orchestrator/crates/rpc/src/registry.rs`), written
 * once for the mock and the tests, which serve and call the procedures through it: `routes.test.ts` reads the two together and
 * fails when they differ, and when a procedure of the schemas has no row.
 */

export type Schema = "chat" | "public";

export type Route = {
  readonly schema: Schema;
  readonly name: string;
  /** A `@stream` procedure: it answers a sequence of frames. */
  readonly stream: boolean;
  readonly verb: "GET" | "POST" | "PUT" | "PATCH" | "DELETE";
  readonly path: string;
  readonly query: readonly string[];
  /** `[argument, header]`. */
  readonly headers: readonly (readonly [string, string])[];
  /** The argument `body` is the JSON body. */
  readonly body: boolean;
  /** The answer is a file (ADR 0133): a stream of `FileFrame` (a head, then the pieces, or a redirect). */
  readonly file?: true;
  /** The call carries a file (ADR 0133): the argument `data` is the raw body, `mediaType` its type, `filename` its name. */
  readonly upload?: true;
};

export const ROUTES: readonly Route[] = [
  {
    schema: "chat",
    name: "listAgents",
    stream: false,
    verb: "GET",
    path: "/api/agents",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "getRegistry",
    stream: false,
    verb: "GET",
    path: "/api/registry",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "runAgent",
    stream: true,
    verb: "POST",
    path: "/agui/agents/{agentId}",
    query: [],
    headers: [["promptUserSignature", "Prompt-User-Signature"]],
    body: true,
  },
  {
    schema: "chat",
    name: "connectThread",
    stream: true,
    verb: "GET",
    path: "/agui/threads/{threadId}/connect",
    query: ["mode"],
    headers: [
      ["lastEventId", "Last-Event-ID"],
      ["deviceId", "X-Vymalo-Device"],
    ],
    body: false,
  },
  {
    schema: "chat",
    name: "connectSharedThread",
    stream: true,
    verb: "GET",
    path: "/agui/shared/{token}/connect",
    query: ["mode"],
    headers: [["lastEventId", "Last-Event-ID"]],
    body: false,
  },
  {
    schema: "chat",
    name: "getThreadHistory",
    stream: false,
    verb: "GET",
    path: "/agui/threads/{threadId}/history",
    query: ["before", "limit", "since", "after"],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "getSharedThreadHistory",
    stream: false,
    verb: "GET",
    path: "/agui/shared/{token}/history",
    query: ["before", "limit", "since", "after"],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "getAgentCapabilities",
    stream: false,
    verb: "GET",
    path: "/agui/agents/{agentId}/capabilities",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "getMe",
    stream: false,
    verb: "GET",
    path: "/api/me",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "getMyUsage",
    stream: false,
    verb: "GET",
    path: "/api/me/usage",
    query: ["month"],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "getMyUsageBreakdown",
    stream: false,
    verb: "GET",
    path: "/api/me/usage/breakdown",
    query: ["month", "by", "limit"],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "getConfig",
    stream: false,
    verb: "GET",
    path: "/api/config",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "listPrompts",
    stream: false,
    verb: "GET",
    path: "/api/prompts",
    query: ["scope", "cursor"],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "createPrompt",
    stream: false,
    verb: "POST",
    path: "/api/prompts",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "getPrompt",
    stream: false,
    verb: "GET",
    path: "/api/prompts/{promptId}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "updatePrompt",
    stream: false,
    verb: "PATCH",
    path: "/api/prompts/{promptId}",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "deletePrompt",
    stream: false,
    verb: "DELETE",
    path: "/api/prompts/{promptId}",
    query: ["revision"],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "renderPrompt",
    stream: false,
    verb: "POST",
    path: "/api/prompts/{promptId}/render",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "shareThread",
    stream: false,
    verb: "PUT",
    path: "/api/threads/{threadId}/share",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "unshareThread",
    stream: false,
    verb: "DELETE",
    path: "/api/threads/{threadId}/share",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "rotateThreadShare",
    stream: false,
    verb: "POST",
    path: "/api/threads/{threadId}/share/rotate",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "getSharedThread",
    stream: false,
    verb: "GET",
    path: "/api/shared/{token}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "listSchedules",
    stream: false,
    verb: "GET",
    path: "/api/schedules",
    query: ["agent"],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "createSchedule",
    stream: false,
    verb: "POST",
    path: "/api/schedules",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "getSchedule",
    stream: false,
    verb: "GET",
    path: "/api/schedules/{scheduleId}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "deleteSchedule",
    stream: false,
    verb: "DELETE",
    path: "/api/schedules/{scheduleId}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "listTeams",
    stream: false,
    verb: "GET",
    path: "/api/teams",
    query: ["cursor"],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "createTeam",
    stream: false,
    verb: "POST",
    path: "/api/teams",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "getTeam",
    stream: false,
    verb: "GET",
    path: "/api/teams/{teamId}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "replaceTeam",
    stream: false,
    verb: "PUT",
    path: "/api/teams/{teamId}",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "deleteTeam",
    stream: false,
    verb: "DELETE",
    path: "/api/teams/{teamId}",
    query: ["revision"],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "decideHandoff",
    stream: false,
    verb: "POST",
    path: "/api/threads/{threadId}/handoffs/{proposal}",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "decideCheckpoint",
    stream: false,
    verb: "POST",
    path: "/api/threads/{threadId}/checkpoints/{checkpoint}",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "deleteAccount",
    stream: false,
    verb: "DELETE",
    path: "/api/accounts/{account}",
    query: ["confirm"],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "reportAnswer",
    stream: false,
    verb: "POST",
    path: "/api/answer-reports",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "listMyCloudAgents",
    stream: false,
    verb: "GET",
    path: "/api/cloud-agents",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "getCloudAgentOffer",
    stream: false,
    verb: "GET",
    path: "/api/cloud-agents/offer",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "createCloudAgent",
    stream: false,
    verb: "POST",
    path: "/api/cloud-agents",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "updateCloudAgent",
    stream: false,
    verb: "PUT",
    path: "/api/cloud-agents/{id}",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "deleteCloudAgent",
    stream: false,
    verb: "DELETE",
    path: "/api/cloud-agents/{id}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "listMyLinks",
    stream: false,
    verb: "GET",
    path: "/api/me/links",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "startGithubLink",
    stream: false,
    verb: "POST",
    path: "/api/me/links/github",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "completeGithubLink",
    stream: false,
    verb: "POST",
    path: "/api/me/links/github/complete",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "deleteGithubLink",
    stream: false,
    verb: "DELETE",
    path: "/api/me/links/github",
    query: ["force"],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "listMyDevices",
    stream: false,
    verb: "GET",
    path: "/api/me/devices",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "registerDevice",
    stream: false,
    verb: "POST",
    path: "/api/me/devices",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "deleteDevice",
    stream: false,
    verb: "DELETE",
    path: "/api/me/devices/{deviceId}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "sendTestPush",
    stream: false,
    verb: "POST",
    path: "/api/me/devices/{deviceId}/test",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "getNotificationSettings",
    stream: false,
    verb: "GET",
    path: "/api/me/notification-settings",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "putNotificationSettings",
    stream: false,
    verb: "PUT",
    path: "/api/me/notification-settings",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "getNotification",
    stream: false,
    verb: "GET",
    path: "/api/me/notifications/{notificationId}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "getThreadNotifications",
    stream: false,
    verb: "GET",
    path: "/api/threads/{threadId}/notifications",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "putThreadNotifications",
    stream: false,
    verb: "PUT",
    path: "/api/threads/{threadId}/notifications",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "listMyApiKeys",
    stream: false,
    verb: "GET",
    path: "/api/me/api-keys",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "createApiKey",
    stream: false,
    verb: "POST",
    path: "/api/me/api-keys",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "revokeApiKey",
    stream: false,
    verb: "DELETE",
    path: "/api/me/api-keys/{keyId}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "createInvitation",
    stream: false,
    verb: "POST",
    path: "/api/admin/invitations",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "listInvitations",
    stream: false,
    verb: "GET",
    path: "/api/admin/invitations",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "revokeInvitation",
    stream: false,
    verb: "DELETE",
    path: "/api/admin/invitations/{invitationId}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "redeemInvitation",
    stream: false,
    verb: "POST",
    path: "/api/me/invitation",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "blockPerson",
    stream: false,
    verb: "POST",
    path: "/api/admin/blocks",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "unblockPerson",
    stream: false,
    verb: "POST",
    path: "/api/admin/blocks/lift",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "listBlocks",
    stream: false,
    verb: "GET",
    path: "/api/admin/blocks",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "assignProfile",
    stream: false,
    verb: "POST",
    path: "/api/admin/limit-profiles/assign",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "unassignProfile",
    stream: false,
    verb: "POST",
    path: "/api/admin/limit-profiles/unassign",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "listProfileAssignments",
    stream: false,
    verb: "GET",
    path: "/api/admin/limit-profiles",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "listToolServers",
    stream: false,
    verb: "GET",
    path: "/api/tool-servers",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "listUserToolServers",
    stream: false,
    verb: "GET",
    path: "/api/user-tool-servers",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "createUserToolServer",
    stream: false,
    verb: "POST",
    path: "/api/user-tool-servers",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "updateUserToolServer",
    stream: false,
    verb: "PATCH",
    path: "/api/user-tool-servers/{serverId}",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "deleteUserToolServer",
    stream: false,
    verb: "DELETE",
    path: "/api/user-tool-servers/{serverId}",
    query: ["revision"],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "authorizeUserToolServer",
    stream: false,
    verb: "POST",
    path: "/api/user-tool-servers/{serverId}/authorize",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "listThreads",
    stream: false,
    verb: "GET",
    path: "/api/threads",
    query: ["limit", "before", "branches", "order", "archived"],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "getThread",
    stream: false,
    verb: "GET",
    path: "/api/threads/{threadId}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "patchThread",
    stream: false,
    verb: "PATCH",
    path: "/api/threads/{threadId}",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "deleteThread",
    stream: false,
    verb: "DELETE",
    path: "/api/threads/{threadId}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "arrangeThread",
    stream: false,
    verb: "PATCH",
    path: "/api/threads/{threadId}/rail",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "putThreadTools",
    stream: false,
    verb: "PUT",
    path: "/api/threads/{threadId}/tools",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "cancelThread",
    stream: false,
    verb: "POST",
    path: "/api/threads/{threadId}/cancel",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "closeChildSession",
    stream: false,
    verb: "POST",
    path: "/api/threads/{threadId}/session/close",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "startChildSession",
    stream: false,
    verb: "POST",
    path: "/api/threads/{threadId}/sessions",
    query: [],
    headers: [["promptUserSignature", "Prompt-User-Signature"]],
    body: true,
  },
  {
    schema: "chat",
    name: "forkThread",
    stream: false,
    verb: "POST",
    path: "/api/threads/{threadId}/fork",
    query: [],
    headers: [["promptUserSignature", "Prompt-User-Signature"]],
    body: true,
  },
  {
    schema: "chat",
    name: "listBranches",
    stream: false,
    verb: "GET",
    path: "/api/threads/{threadId}/branches",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "searchThreads",
    stream: false,
    verb: "POST",
    path: "/api/search/threads",
    query: [],
    headers: [],
    body: true,
  },
  {
    schema: "chat",
    name: "exportThread",
    stream: false,
    verb: "GET",
    path: "/api/threads/{threadId}/export",
    query: [],
    headers: [["webRevision", "X-Web-Revision"]],
    body: false,
    file: true,
  },
  {
    schema: "chat",
    name: "listThreadArtifacts",
    stream: false,
    verb: "GET",
    path: "/api/threads/{threadId}/artifacts",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "readArtifact",
    stream: false,
    verb: "GET",
    path: "/api/threads/{threadId}/artifacts/{sha256}",
    query: ["download"],
    headers: [],
    body: false,
    file: true,
  },
  {
    schema: "chat",
    name: "readSharedArtifact",
    stream: false,
    verb: "GET",
    path: "/api/shared/{token}/artifacts/{sha256}",
    query: ["download"],
    headers: [],
    body: false,
    file: true,
  },
  {
    schema: "chat",
    name: "uploadAttachment",
    stream: false,
    verb: "POST",
    path: "/api/threads/{threadId}/attachments",
    query: [],
    headers: [],
    body: false,
    upload: true,
  },
  {
    schema: "chat",
    name: "importThread",
    stream: false,
    verb: "POST",
    path: "/api/thread-imports",
    query: ["agentId", "title"],
    headers: [],
    body: false,
    upload: true,
  },
  {
    schema: "chat",
    name: "uploadFile",
    stream: false,
    verb: "POST",
    path: "/api/files/{threadId}",
    query: [],
    headers: [],
    body: false,
    upload: true,
  },
  {
    schema: "chat",
    name: "readFile",
    stream: false,
    verb: "GET",
    path: "/api/files/{threadId}/{sha256}",
    query: [],
    headers: [],
    body: false,
    file: true,
  },
  {
    schema: "chat",
    name: "deleteFile",
    stream: false,
    verb: "DELETE",
    path: "/api/files/{threadId}/{sha256}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "chat",
    name: "deleteThreadFiles",
    stream: false,
    verb: "DELETE",
    path: "/api/files/{threadId}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "public",
    name: "getPublicAuth",
    stream: false,
    verb: "GET",
    path: "/api/public/auth",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "public",
    name: "getPublicSharedThread",
    stream: false,
    verb: "GET",
    path: "/api/public/shared/{token}",
    query: [],
    headers: [],
    body: false,
  },
  {
    schema: "public",
    name: "getPublicSharedThreadHistory",
    stream: false,
    verb: "GET",
    path: "/agui/public/shared/{token}/history",
    query: ["before", "limit", "since", "after"],
    headers: [],
    body: false,
  },
  {
    schema: "public",
    name: "readPublicSharedArtifact",
    stream: false,
    verb: "GET",
    path: "/api/public/shared/{token}/artifacts/{sha256}",
    query: ["download"],
    headers: [],
    body: false,
    file: true,
  },
  {
    schema: "public",
    name: "connectPublicSharedThread",
    stream: true,
    verb: "GET",
    path: "/agui/public/shared/{token}/connect",
    query: ["mode"],
    headers: [["lastEventId", "Last-Event-ID"]],
    body: false,
  },
];

export const routeOf = (name: string): Route | undefined => ROUTES.find((r) => r.name === name);

/** `null` and `undefined` members of an object, at any depth, dropped: CrateStack writes an absent optional as `null`. */
export function withoutNulls(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(withoutNulls);
  if (value !== null && typeof value === "object") {
    const out: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(value))
      if (v !== null && v !== undefined) out[k] = withoutNulls(v);
    return out;
  }
  return value;
}

export type RestCall = {
  method: string;
  /** The path, escaped, with no query. */
  path: string;
  query: URLSearchParams;
  headers: Record<string, string>;
  /** The JSON body, when the procedure has one. */
  body?: unknown;
};

type Args = Record<string, unknown>;

/** The HTTP request a procedure call stands for (the table, read forwards). */
export function restCall(route: Route, args: Args): RestCall {
  const path = route.path.replace(/\{(\w+)\}/g, (_, name: string) =>
    encodeURIComponent(String(args[name] ?? "")),
  );
  const query = new URLSearchParams();
  for (const name of route.query) {
    const v = args[name];
    if (v !== null && v !== undefined) query.set(name, String(v));
  }
  const headers: Record<string, string> = {};
  for (const [arg, header] of route.headers) {
    const v = args[arg];
    if (v !== null && v !== undefined) headers[header] = String(v);
  }
  return {
    method: route.verb,
    path,
    query,
    headers,
    ...(route.body && args.body !== undefined ? { body: withoutNulls(args.body) } : {}),
  };
}

const escaped = (s: string) => s.replace(/[.*+?^$()|[\]\\]/g, "\\$&");
const MATCHERS = ROUTES.map((route) => ({
  route,
  names: [...route.path.matchAll(/\{(\w+)\}/g)].map((m) => m[1] ?? ""),
  pattern: new RegExp(
    `^${route.path
      .split(/\{\w+\}/)
      .map(escaped)
      .join("([^/]+)")}$`,
  ),
}));

/** The procedure an HTTP request stood for, and its path arguments (the table, read backwards). */
export function procedureOf(
  method: string,
  pathname: string,
): { route: Route; params: Record<string, string> } | undefined {
  for (const { route, names, pattern } of MATCHERS) {
    if (route.verb !== method) continue;
    const m = pattern.exec(pathname);
    if (!m) continue;
    const params: Record<string, string> = {};
    names.forEach((n, i) => {
      params[n] = decodeURIComponent(m[i + 1] ?? "");
    });
    return { route, params };
  }
  return undefined;
}

const isInt = (route: Route, name: string, v: string) =>
  (INT_ARGS[route.name] ?? []).includes(name) && /^-?\d+$/.test(v);

/**
 * The arguments of a procedure for an HTTP request (the table, read backwards): the path values, the query parameters (numbers
 * where the schema says `Int`), the headers and the JSON body.
 */
export function argsOf(
  route: Route,
  params: Record<string, string>,
  query: URLSearchParams,
  header: (name: string) => string | null,
  body: unknown,
): Args {
  const args: Args = {};
  // a path value is text; the schema says which are numbers
  for (const [name, v] of Object.entries(params))
    args[name] = isInt(route, name, v) ? Number(v) : v;
  for (const name of route.query) {
    const v = query.get(name);
    if (v === null) continue;
    if ((BOOL_ARGS[route.name] ?? []).includes(name) && /^(1|true|0|false)$/.test(v)) {
      args[name] = v === "1" || v === "true";
    } else args[name] = isInt(route, name, v) ? Number(v) : v;
  }
  for (const [arg, name] of route.headers) {
    const v = header(name);
    if (v !== null) args[arg] = isInt(route, arg, v) ? Number(v) : v;
  }
  if (route.body && body !== undefined) args.body = body;
  return args;
}

/** The arguments the schemas type `Int?`, by procedure (`routes.test.ts` reads them from the schemas); the others are text. */
/** The arguments that are booleans, which a query string writes as `1`, `true`, `0` or `false`. */
export const BOOL_ARGS: Readonly<Record<string, readonly string[]>> = {
  readArtifact: ["download"],
  readSharedArtifact: ["download"],
  readPublicSharedArtifact: ["download"],
  deleteGithubLink: ["force"],
};

export const INT_ARGS: Readonly<Record<string, readonly string[]>> = {
  decideHandoff: ["proposal"],
  decideCheckpoint: ["checkpoint"],
  listThreads: ["limit"],
  getMyUsageBreakdown: ["limit"],
  getThreadHistory: ["before", "limit", "since", "after"],
  getSharedThreadHistory: ["before", "limit", "since", "after"],
  getPublicSharedThreadHistory: ["before", "limit", "since", "after"],
  connectThread: ["lastEventId"],
  connectSharedThread: ["lastEventId"],
  connectPublicSharedThread: ["lastEventId"],
};
