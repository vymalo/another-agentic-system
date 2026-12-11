import { useSyncExternalStore } from "react";
import { isInterfaceTag } from "@/features/locale/lib/locale";
import { api } from "@/lib/api/client";
import { DEFAULT_LANGUAGES } from "@/lib/language";

/** The `ui` section of `GET /api/config` (ADR 0034), every key with the default a missing one has. */
export type UiConfig = {
  /** Whether a thread's description is shown (ADR 0035). The API returns it either way. */
  showDescriptions: boolean;
  /**
   * The interface languages the deployment offers (ADR 0085, `ui.languages`): BCP 47 tags, in its order. **Absent**
   * from an older orchestrator, which names none, and the web then offers `DEFAULT_LANGUAGES`.
   */
  languages?: readonly string[];
  /**
   * How a long thread is opened (ADR 0059). **Present only when the orchestrator serves the history route**: an older one, or a
   * configuration it does not know, leaves it out, and the thread is replayed from its first event.
   */
  history?: {
    initialTurns: number;
    pageTurns: number;
    maxTurns: number;
    /** The version of the frames the route writes (`projection` of a page). */
    projection: number;
    /** Whether to open a thread from its history; false is a replay. */
    windowed: boolean;
  };
  /**
   * `search` of `GET /api/config` (ADR 0068), which is not under `ui`: **its presence is the capability**, so an orchestrator
   * that does not serve `searchThreads` leaves it out and the web draws no search box. The numbers are what the server enforces.
   */
  search?: { maxQueryLength: number; maxTerms: number };
  /**
   * `prompts` of `GET /api/config` (ADR 0070): **its presence is the capability**, so an orchestrator without the prompt library
   * leaves it out and the web offers none. The numbers are what the server enforces, to bound what the form accepts.
   */
  prompts?: { limit: number; maxVariables: number; maxBodyBytes: number; maxRenderedBytes: number };
  /**
   * `teams` of `GET /api/config` (ADR 0074, docs/api/teams-v1.md): **its presence is the capability**, so a deployment without
   * team presets leaves it out and the web offers no editor. The numbers are what the server enforces.
   */
  teams?: TeamsLimits;
};

export type TeamsLimits = {
  limit: number;
  minMembers: number;
  maxMembers: number;
  maxCharterBytes: number;
  minMaxHandoffs: number;
  maxMaxHandoffs: number;
  defaultMaxHandoffs: number;
  minPushTokens: number;
  maxPushTokens: number;
  defaultPushTokens: number;
};

export const DEFAULT_UI_CONFIG: UiConfig = { showDescriptions: true };

type State = { loaded: boolean; config: UiConfig };

/**
 * The configuration changes only when the orchestrator restarts, so it is read once per page load
 * and every component that asks shares the answer. Until it is known nothing it can hide is drawn
 * (a description that is then taken away would flash); a configuration that cannot be read leaves
 * the defaults, which is what a client does with a key it does not know, and is tried again by
 * the next component that asks.
 */
let state: State = { loaded: false, config: DEFAULT_UI_CONFIG };
let started = false;
const listeners = new Set<() => void>();

function set(next: State) {
  state = next;
  for (const listener of listeners) listener();
}

/** `ui.history`, if it says what a client needs to open a thread from it; else none (the log is replayed). */
function historyOf(value: unknown): UiConfig["history"] | undefined {
  if (typeof value !== "object" || value === null) return undefined;
  const h = value as Record<string, unknown>;
  const count = (v: unknown): number | undefined =>
    typeof v === "number" && Number.isInteger(v) && v >= 1 ? v : undefined;
  const initialTurns = count(h.initialTurns);
  const pageTurns = count(h.pageTurns);
  const maxTurns = count(h.maxTurns);
  const projection = count(h.projection);
  if (!initialTurns || !pageTurns || !maxTurns || !projection) return undefined;
  return { initialTurns, pageTurns, maxTurns, projection, windowed: h.windowed === true };
}

/** `search` of the configuration, if it names both limits as positive whole numbers; else none (no box). */
export function searchOf(value: unknown): UiConfig["search"] | undefined {
  if (typeof value !== "object" || value === null) return undefined;
  const s = value as Record<string, unknown>;
  const count = (v: unknown): number | undefined =>
    typeof v === "number" && Number.isInteger(v) && v >= 1 ? v : undefined;
  const maxQueryLength = count(s.maxQueryLength);
  const maxTerms = count(s.maxTerms);
  return maxQueryLength && maxTerms ? { maxQueryLength, maxTerms } : undefined;
}

/** `prompts` of the configuration, if it names its four limits as positive whole numbers; else none (no library). */
export function promptsOf(value: unknown): UiConfig["prompts"] | undefined {
  if (typeof value !== "object" || value === null) return undefined;
  const p = value as Record<string, unknown>;
  const count = (v: unknown): number | undefined =>
    typeof v === "number" && Number.isInteger(v) && v >= 1 ? v : undefined;
  const limit = count(p.limit);
  const maxVariables = count(p.maxVariables);
  const maxBodyBytes = count(p.maxBodyBytes);
  const maxRenderedBytes = count(p.maxRenderedBytes);
  return limit && maxVariables && maxBodyBytes && maxRenderedBytes
    ? { limit, maxVariables, maxBodyBytes, maxRenderedBytes }
    : undefined;
}

const TEAMS_KEYS = [
  "limit",
  "minMembers",
  "maxMembers",
  "maxCharterBytes",
  "minMaxHandoffs",
  "maxMaxHandoffs",
  "defaultMaxHandoffs",
  "minPushTokens",
  "maxPushTokens",
  "defaultPushTokens",
] as const satisfies readonly (keyof TeamsLimits)[];

/** `teams` of the configuration, if it names all ten constants as positive whole numbers; else none (no editor). */
export function teamsOf(value: unknown): UiConfig["teams"] | undefined {
  if (typeof value !== "object" || value === null) return undefined;
  const t = value as Record<string, unknown>;
  const out: Partial<TeamsLimits> = {};
  for (const key of TEAMS_KEYS) {
    const n = t[key];
    if (typeof n !== "number" || !Number.isInteger(n) || n < 1) return undefined;
    out[key] = n;
  }
  return out as TeamsLimits;
}

/**
 * `ui.languages` of the configuration, if it is an array of the tags this client sends, deduped
 * case-insensitively and never empty; else none (an older orchestrator, and the web offers `DEFAULT_LANGUAGES`).
 * One element that is not a string, or not an interface tag, refuses the whole list: a deployment that cannot
 * say its languages correctly is not half understood.
 */
export function languagesOf(value: unknown): readonly string[] | undefined {
  if (!Array.isArray(value) || value.length === 0) return undefined;
  const tags: string[] = [];
  const seen = new Set<string>();
  for (const item of value) {
    if (typeof item !== "string" || !isInterfaceTag(item)) return undefined;
    const folded = item.toLowerCase();
    if (seen.has(folded)) continue;
    seen.add(folded);
    tags.push(item);
  }
  return tags.length > 0 ? tags : undefined;
}

function load() {
  if (started) return;
  started = true;
  api
    .getConfig({})
    .then(({ data }) => {
      if (!data) throw new Error("no configuration");
      const shown = data.ui?.showDescriptions;
      const history = historyOf(data.ui?.history);
      const languages = languagesOf(data.ui?.languages);
      const search = searchOf(data.search);
      const prompts = promptsOf(data.prompts);
      const teams = teamsOf(data.teams);
      set({
        loaded: true,
        config: {
          showDescriptions: typeof shown === "boolean" ? shown : DEFAULT_UI_CONFIG.showDescriptions,
          ...(languages ? { languages } : {}),
          ...(history ? { history } : {}),
          ...(search ? { search } : {}),
          ...(prompts ? { prompts } : {}),
          ...(teams ? { teams } : {}),
        },
      });
    })
    .catch(() => {
      started = false;
      set({ loaded: true, config: DEFAULT_UI_CONFIG });
    });
}

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  load();
  return () => {
    listeners.delete(listener);
  };
};

const SERVER: State = { loaded: false, config: DEFAULT_UI_CONFIG };

/** What a page that asks nothing knows: the defaults, at once. */
const UNASKED: State = { loaded: true, config: DEFAULT_UI_CONFIG };
const unasked = () => () => {};

/**
 * The public configuration the web follows; `loaded` is false until the first answer. With `asked` false it is not read at all
 * and is the defaults at once: `GET /api/config` is behind the identity layer, and the signed-in client holds a request that
 * is refused with a 401 for a sign-in (`withSessionRefresh`), which a reader of a public link, who has none, must never wait for.
 */
export function useUiConfig(asked = true): State {
  return useSyncExternalStore(
    asked ? subscribe : unasked,
    () => (asked ? state : UNASKED),
    () => (asked ? SERVER : UNASKED),
  );
}

/** Whether descriptions are drawn: once the configuration is known, and it does not hide them. */
export function useShowDescriptions(): boolean {
  const { loaded, config } = useUiConfig();
  return loaded && config.showDescriptions;
}

/** Forgets what was read, for tests. */
export function resetUiConfig() {
  started = false;
  state = { loaded: false, config: DEFAULT_UI_CONFIG };
}

/** What the search box needs from the configuration: its limits, or `undefined` while unknown or when the server has no search. */
export function useSearchConfig(): UiConfig["search"] {
  return useUiConfig().config.search;
}

/** What the prompt library needs from the configuration: its limits, or `undefined` while unknown or when the server has none. */
export function usePromptsConfig(): UiConfig["prompts"] {
  return useUiConfig().config.prompts;
}

/**
 * The interface languages the deployment offers, in its order: `ui.languages`, or `DEFAULT_LANGUAGES` when it names
 * none (an older orchestrator) or its list is malformed. The picker draws them; a person's choice is `lib/language.ts`.
 */
export function useLanguages(): readonly string[] {
  return useUiConfig().config.languages ?? DEFAULT_LANGUAGES;
}
