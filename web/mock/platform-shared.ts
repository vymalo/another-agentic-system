/*
 * The shared kinds of the mock's Platform API (`platform.ts`): a few objects of each, in the shapes the real API
 * writes them (`platform.test.ts` checks them against its OpenAPI document). A secret is a name and a key.
 */
import type { SharedObject } from "../src/lib/platform/types";

/** The member of each list answer, by the path's collection. */
export const SHARED_MEMBERS: Readonly<Record<string, string>> = {
  models: "models",
  "tool-servers": "toolServers",
  environments: "environments",
  "security-profiles": "securityProfiles",
  "tool-universes": "toolUniverses",
  policies: "policies",
  routes: "routes",
};

/** The words the API's 404 uses for each. */
export const SHARED_WHAT: Readonly<Record<string, string>> = {
  models: "model",
  "tool-servers": "tool server",
  environments: "environment",
  "security-profiles": "security profile",
  "tool-universes": "tool universe",
  policies: "policy",
  routes: "route",
};

const condition = (type: string, ok: boolean, reason: string, message: string) => ({
  type,
  status: (ok ? "True" : "False") as "True" | "False",
  reason,
  message,
  lastTransitionTime: "2026-11-14T10:00:00Z",
});

const accepted = condition("Accepted", true, "Valid", "the object is valid");

const object = (
  name: string,
  title: string | null,
  form: Record<string, unknown> | null,
  rest: Partial<SharedObject> = {},
): SharedObject => {
  const usedBy = rest.usedBy ?? [];
  return {
    name,
    title,
    managedBy: "dashboard",
    deleting: false,
    usedByCount: usedBy.length,
    status: { conditions: [accepted], usedBy, observedGeneration: 1 },
    representation: form
      ? { form: { name, ...(title ? { title } : {}), ...form } }
      : {
          yamlOnly: [{ object: "AccessPolicy", path: "spec.rules", reason: "no form says it" }],
        },
    ...rest,
    usedBy,
  };
};

export const PLATFORM_SHARED: Record<string, SharedObject[]> = {
  models: [
    object(
      "gateway",
      "Gateway",
      {
        baseUrl: { value: "https://gateway.example.com/v1" },
        apiKey: { secret: "agent-models", key: "GATEWAY_API_KEY" },
        models: ["chat-model", "coding-model"],
        reasoning: { "coding-model": ["low", "high"] },
        reasoningWires: { "coding-model": "reasoning_effort" },
      },
      { usedBy: ["builder", "chat"] },
    ),
    object("local", "Local", {
      baseUrl: { secret: { secret: "local-model", key: "URL" } },
      models: ["local-model"],
    }),
  ],
  "tool-servers": [
    object(
      "search",
      "Web search",
      {
        url: "https://search.example.com/mcp",
        headers: {
          Authorization: { prefix: "Bearer ", secret: { secret: "search-key", key: "TOKEN" } },
        },
        tools: ["search", "fetch"],
        optional: true,
        files: false,
        when: { keywords: ["search", "look up"] },
      },
      {
        usedBy: ["chat"],
        status: {
          conditions: [accepted, condition("Reachable", false, "Unreachable", "no answer in time")],
          usedBy: ["chat"],
          observedGeneration: 2,
          probe: { tools: ["fetch", "search"], toolsMore: 3 },
        },
      },
    ),
    object(
      "tickets",
      "Tickets",
      { url: "https://tickets.example.com/mcp" },
      { managedBy: "gitops", deleting: true },
    ),
  ],
  environments: [
    object(
      "large",
      null,
      {
        image: { ref: "registry.example/agent:1" },
        resources: { requests: { cpu: "1", memory: "2Gi" }, limits: { memory: "4Gi" } },
        volumes: [{ name: "work", scope: "agent", mountPath: "/work", source: { emptyDir: {} } }],
        audienceTokens: [
          { name: "api", audience: "tickets", mountPath: "/tokens", expirationSeconds: 3600 },
        ],
        cache: { existingClaim: "cache" },
        terminationGracePeriodSeconds: 60,
      },
      { usedBy: ["builder"] },
    ),
  ],
  "security-profiles": [
    object(
      "restricted",
      "Restricted",
      {
        runAsNonRoot: true,
        runAsUser: 10001,
        runAsGroup: 10001,
        fsGroup: 10001,
        privileged: false,
        capabilities: { drop: ["ALL"] },
        images: { requireDigest: true },
      },
      { usedBy: ["builder"] },
    ),
  ],
  "tool-universes": [
    object(
      "coding",
      null,
      {
        extends: ["base"],
        mcpServers: {
          search: { provider: "search", include: ["search"] },
          docs: { url: "https://docs.example.com/mcp", optional: true },
        },
        allowInsecureHttp: false,
      },
      { usedBy: ["builder"] },
    ),
  ],
  policies: [
    object("developers", "Developers only", { audience: ["developers"] }),
    object("imported", "Imported", null, { managedBy: "gitops" }),
  ],
  routes: [
    object("chat-public", null, {
      agent: "chat",
      provider: "external",
      hostnames: ["chat.agents.example.com"],
      public: false,
      tlsSecret: "chat-tls",
    }),
  ],
};
