import type { Info, SharedObject } from "@/lib/platform/types";
import type { AgentFormKind } from "./agent-form";
import { widening } from "./audience";
import { type EditField, type Form, safeImage, safeUrl } from "./kinds";

/*
 * The four shared objects an agent may name instead of saying a thing itself: the boxes, what the Platform API
 * refuses beside each, and what a choice adds to the agent's reach. For the three agent forms. A claim is made only when both the old and the new side could be read.
 */

export type PickMember = "environment" | "securityProfile" | "toolUniverse" | "policy";

/** The list of one kind, as far as this person could read it. */
export type Catalog = {
  state: "loading" | "ready" | "forbidden" | "failed";
  objects: readonly SharedObject[];
  retry: () => void;
};
export type Catalogs = Record<PickMember, Catalog>;

/** The API's resource of each member. */
export const PICK_RESOURCES: Record<PickMember, string> = {
  environment: "environments",
  securityProfile: "security-profiles",
  toolUniverse: "tool-universes",
  policy: "policies",
};

const record = (v: unknown): Form =>
  typeof v === "object" && v !== null && !Array.isArray(v) ? (v as Form) : {};
const strings = (v: unknown): string[] =>
  Array.isArray(v) ? v.filter((s): s is string => typeof s === "string") : [];
const set = (v: unknown) =>
  Array.isArray(v)
    ? v.some((s) => s !== "")
    : v !== undefined && v !== null && v !== false && v !== "";

/** What each member stands for: the Platform API refuses both together. `audience`: an empty list too. */
const STANDS_FOR: Partial<Record<PickMember, { keys: readonly string[]; line: string }>> = {
  environment: {
    keys: ["image"],
    line: "An environment brings the image. Clear Image, or choose no environment.",
  },
  toolUniverse: {
    keys: ["toolServers", "allowInsecureHttp"],
    line: "A tool universe brings the tools. Empty Tool servers and turn off plain http, or choose no tool universe.",
  },
  policy: {
    keys: ["audience"],
    line: "A policy says who may use it. Empty Who may use it, or choose no policy.",
  },
};

/** The boxes that have nothing to say under this draft: a shared object stands for them, and they are empty. */
export const stoodFor = (draft: Form): string[] =>
  Object.entries(STANDS_FOR).flatMap(([member, { keys }]) =>
    set(draft[member]) ? keys.filter((key) => !set(draft[key])) : [],
  );

const UNFIT_LINE =
  "This environment has an image, a cache, volumes or service account tokens, which an A2A image cannot take. Choose another, or none.";

/**
 * Why the Platform API would refuse this draft, or `null`. Nothing is cleared for the person. An environment stands
 * for no box of an A2A image, whose image is its own: one that holds an image, a cache, volumes or service account tokens is refused whole.
 */
export function refusedTogether(
  kind: AgentFormKind,
  draft: Form,
  environments: Catalog,
): string | null {
  const lines = Object.entries(STANDS_FOR).flatMap(([member, { keys, line }]) =>
    set(draft[member]) && keys.some((key) => set(draft[key])) ? [line] : [],
  );
  const environment =
    kind === "a2a" && set(draft.environment) ? formOf(environments, draft.environment) : undefined;
  const some = (list: unknown) => Array.isArray(list) && list.length > 0;
  const { image, cache, volumes, audienceTokens } = environment ?? {};
  if (image || cache || some(volumes) || some(audienceTokens)) {
    lines.push(UNFIT_LINE);
  }
  return lines.join(" ") || null;
}

/** `form` as it is sent: an empty list of its own beside a policy is not said, which the API takes as both. */
export function withoutEmptied(form: Form): Form {
  if (!set(form.policy) || !Array.isArray(form.audience) || set(form.audience)) return form;
  const { audience, ...rest } = form;
  return rest;
}

/** The form of the named object; `undefined`: it cannot be read. */
function formOf(catalog: Catalog, name: unknown): Form | undefined {
  const found = catalog.objects.find((o) => o.name === name);
  return found && "form" in found.representation ? found.representation.form : undefined;
}

/** Who may use the agent under this draft; `undefined`: its policy cannot be read. */
function admitted(draft: Form, policies: Catalog): string[] | undefined {
  if (!set(draft.policy)) return strings(draft.audience);
  const policy = formOf(policies, draft.policy);
  return policy && strings(policy.audience);
}

/** The line that says more people get in, through a policy or the agent's own roles. */
export function peopleWidening(base: Form, draft: Form, policies: Catalog): string | null {
  const before = admitted(base, policies);
  const after = admitted(draft, policies);
  return before && after ? widening(before, after) : null;
}

/** A tool source, by what it calls; `include` empty: every tool it offers. */
type Source = { at: string; name: string; include: string[] };
type Tools = { sources: Source[]; github: boolean; insecure: boolean };

/** A universe with the ones it builds on, parents first and a later entry winning; `undefined`: one cannot be read. */
function flattened(catalog: Catalog, name: unknown, seen: string[] = []): Tools | undefined {
  const form = formOf(catalog, name);
  if (!form || seen.includes(String(name))) return undefined;
  const servers = new Map<string, Source>();
  let github = false;
  for (const parent of strings(form.extends)) {
    const tools = flattened(catalog, parent, [...seen, String(name)]);
    if (!tools) return undefined;
    github ||= tools.github;
    for (const source of tools.sources) servers.set(source.name, source);
  }
  for (const [key, value] of Object.entries(record(form.mcpServers))) {
    const { provider, url, include } = record(value);
    const at = typeof provider === "string" ? `provider ${provider}` : `url ${String(url)}`;
    servers.set(key, { at, name: key, include: strings(include) });
  }
  const sidecar = record(form.githubMcp);
  return {
    sources: [...servers.values()],
    github: github || sidecar.sidecar === true || typeof sidecar.host === "string",
    // read from the named universe only
    insecure: form.allowInsecureHttp === true,
  };
}

function toolsOf(draft: Form, universes: Catalog, deploymentGithub: boolean): Tools | undefined {
  if (set(draft.toolUniverse)) return flattened(universes, draft.toolUniverse);
  return {
    sources: strings(draft.toolServers).map((name) => ({
      at: `provider ${name}`,
      name,
      include: [],
    })),
    github: deploymentGithub,
    insecure: draft.allowInsecureHttp === true,
  };
}

function toolsAdded(
  base: Form,
  draft: Form,
  universes: Catalog,
  github: boolean,
): string | undefined {
  // the person's own list has its own box, which says what each server gets
  if ((base.toolUniverse ?? undefined) === (draft.toolUniverse ?? undefined)) return undefined;
  const before = toolsOf(base, universes, github);
  const after = toolsOf(draft, universes, github);
  if (!before || !after) return undefined;
  const wider = after.sources.filter(
    (source) =>
      !before.sources.some(
        (had) =>
          had.at === source.at &&
          (had.include.length === 0 ||
            (source.include.length > 0 && source.include.every((t) => had.include.includes(t)))),
      ),
  );
  const names = wider.map((s) =>
    s.at.startsWith("url ") ? (safeUrl(s.at.slice(4)) ?? s.name) : s.name,
  );
  const added = [
    names.length > 0 ? `tool servers ${names.join(", ")}` : "",
    after.github && !before.github ? "the GitHub tools" : "",
    after.insecure && !before.insecure ? "plain http:// servers" : "",
  ].filter(Boolean);
  return added.length > 0 ? `Adds: ${added.join("; ")}.` : undefined;
}

function digestLifted(base: Form, draft: Form, profiles: Catalog): string | undefined {
  const needs = (form: Form) => {
    if (!set(form.securityProfile)) return false;
    const profile = formOf(profiles, form.securityProfile);
    return profile && record(profile.images).requireDigest === true;
  };
  return needs(base) === true && needs(draft) === false
    ? "The image no longer has to be pinned to a digest."
    : undefined;
}

function environmentAdds(base: Form, draft: Form, environments: Catalog): string | undefined {
  if (!set(draft.environment) || base.environment === draft.environment) return undefined;
  const after = formOf(environments, draft.environment);
  const before = set(base.environment)
    ? formOf(environments, base.environment)
    : // without one, the image is the agent's own and the deployment gives no tokens
      { image: { ref: base.image } };
  if (!after || !before) return undefined;
  const tokens = (form: Form) =>
    (Array.isArray(form.audienceTokens) ? form.audienceTokens : []).map((t) =>
      String(record(t).audience),
    );
  const image = record(after.image).ref;
  const given = tokens(after).filter((audience) => !tokens(before).includes(audience));
  const lines = [
    set(image) && image !== record(before.image).ref
      ? `Runs the image ${safeImage(image) ?? "that the environment names"}, which sees what the agent sees.`
      : "",
    given.length > 0 ? `Gets service account tokens for: ${given.join(", ")}.` : "",
  ].filter(Boolean);
  return lines.join(" ") || undefined;
}

const LABELS: Record<PickMember, string> = {
  environment: "Environment",
  securityProfile: "Security profile",
  toolUniverse: "Tool universe",
  policy: "Policy",
};

const ENVIRONMENT_HINTS: Record<AgentFormKind, string> = {
  coder:
    "A shared set of image, resources and volumes. None: the agent's own image or the operator's, with the deployment's resources and volumes.",
  folder:
    "A shared set of image, resources and volumes. None: the agent's own image or the operator's, with the deployment's resources.",
  a2a: "A shared set of resources and a stop grace period. An A2A image can take none that holds an image, a cache, volumes or service account tokens. None: the deployment's resources.",
};

/**
 * The boxes a kind has, for this draft. `base` is the form as read, which a choice is compared with; `info` says what
 * "none" means on this deployment. An A2A image gets no tools, so it has no universe.
 */
export function pickFields(
  kind: AgentFormKind,
  draft: Form,
  base: Form,
  catalogs: Catalogs,
  info: Pick<Info, "defaults"> | undefined,
): Partial<Record<PickMember, EditField>> {
  // the deployment gives its GitHub tools to coders only
  const github = kind === "coder" && Boolean(record(info?.defaults?.coder).githubMcp);
  const hints: Record<PickMember, string> = {
    environment: ENVIRONMENT_HINTS[kind],
    securityProfile: "None: the deployment's security settings.",
    toolUniverse: github
      ? "A shared set of tools. None: the tool servers listed here, and the deployment's GitHub tools."
      : "A shared set of tools. None: the tool servers listed here.",
    policy:
      "A shared list of who may use it. None: the roles listed here; with none, administrators only.",
  };
  const notes: Record<PickMember, string | undefined> = {
    // an A2A image takes no environment with an image or tokens: the line at Save says so
    environment: kind === "a2a" ? undefined : environmentAdds(base, draft, catalogs.environment),
    securityProfile: digestLifted(base, draft, catalogs.securityProfile),
    toolUniverse: toolsAdded(base, draft, catalogs.toolUniverse, github),
    // said with the audience box's line, below the form
    policy: undefined,
  };
  const field = (member: PickMember): EditField => {
    const { state, objects, retry } = catalogs[member];
    return {
      key: member,
      label: LABELS[member],
      type: "shared",
      hint: hints[member],
      note: notes[member],
      pick: { state, retry, names: objects.map((o) => o.name) },
    };
  };
  return {
    environment: field("environment"),
    securityProfile: field("securityProfile"),
    toolUniverse: kind === "a2a" ? undefined : field("toolUniverse"),
    policy: field("policy"),
  };
}

/** The boxes of a form with the picks among them, each before what it stands for. */
export function withPicks(
  fields: readonly EditField[],
  picks: Partial<Record<PickMember, EditField>>,
): EditField[] {
  const result = [...fields];
  const before = (field: EditField | undefined, ...keys: string[]) => {
    if (!field) return;
    const at = result.findIndex((f) => keys.includes(f.key));
    result.splice(at < 0 ? result.length : at, 0, field);
  };
  before(picks.toolUniverse, "toolServers", "allowInsecureHttp");
  before(picks.policy, "audience");
  before(picks.environment, "image", "agent.image");
  before(picks.securityProfile, "environment");
  return result;
}
