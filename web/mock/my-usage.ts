/**
 * The mock's `GET /api/me/usage` (`getMyUsage`, ADR 0065): the answers a session holds and how a query is read.
 * (`usage.ts` is another thing: the run accounting of `RUN_FINISHED.usage`.)
 *
 * A test sets the answers of its own session with `POST /__mock/my-usage`: a JSON object of month (`YYYY-MM`) to
 * the `MyUsage` the page is given for it, and `"*"` for the answer of every month it names none for (its `month` is
 * the month asked, so a test need not know the current month). A month nothing is set for is an empty, complete
 * answer, as the orchestrator's is for a month its ledger holds nothing for. The mock prices nothing: a test writes
 * the amounts it wants drawn.
 */
import type { components } from "./schema-types";

export type MyUsage = components["schemas"]["MyUsage"];

const MONTH = /^[0-9]{4}-(0[1-9]|1[0-2])$/;

/** The empty month of a deployment that prices in USD: complete, at zero. */
export function emptyUsage(month: string): MyUsage {
  return {
    month,
    currency: "USD",
    prices: "sha256:0123456789abcdef",
    tasks: 0,
    models: [],
    sandbox: [],
    unmeasured: [],
    clients: [],
    total: {
      amount: "0.000000",
      currency: "USD",
      complete: true,
      unpriced: { models: [], sandbox: 0, unmeasured: 0 },
    },
  };
}

const utcMonth = (now: Date) =>
  `${String(now.getUTCFullYear()).padStart(4, "0")}-${String(now.getUTCMonth() + 1).padStart(2, "0")}`;

/** The month a request asks for, or the 400's words: one `month` of the right shape and no other key. */
export function readQuery(
  params: URLSearchParams,
  now: Date = new Date(),
): { month: string } | { error: string } {
  for (const key of new Set(params.keys())) {
    if (key !== "month") return { error: `\`${key}\` is not a parameter of this route` };
  }
  const all = params.getAll("month");
  if (all.length > 1) return { error: "`month` is given more than once" };
  const month = all[0];
  if (month === undefined) return { month: utcMonth(now) };
  return MONTH.test(month) ? { month } : { error: "`month` is `YYYY-MM`" };
}

/** What a session holds, as `POST /__mock/my-usage` sets it: the body, or `null` when it is not that. */
export function parseAnswers(body: unknown): Record<string, MyUsage> | null {
  if (typeof body !== "object" || body === null || Array.isArray(body)) return null;
  const answers = body as Record<string, MyUsage>;
  for (const key of Object.keys(answers)) if (key !== "*" && !MONTH.test(key)) return null;
  return answers;
}

/** The answer for `month`: the session's own for it, else its `"*"`, else an empty month. */
export function answerFor(answers: Record<string, MyUsage>, month: string): MyUsage {
  const own = answers[month] ?? answers["*"];
  return own ? { ...own, month } : emptyUsage(month);
}

export type MyUsageBreakdown = components["schemas"]["MyUsageBreakdown"];

const CUTS = ["day", "kind", "conversation", "agent"] as const;
const MAX_LIMIT = 200;

/**
 * The query of `GET /api/me/usage/breakdown` (`getMyUsageBreakdown`, ADR 0065 amended 2026-12-11): `by` (required),
 * `month` (the current UTC month when absent) and `limit` (1 to 200), and no other key, `owner` included.
 */
export function readBreakdownQuery(
  params: URLSearchParams,
  now: Date = new Date(),
): { month: string; by: (typeof CUTS)[number]; limit: number | undefined } | { error: string } {
  for (const key of new Set(params.keys())) {
    if (key !== "month" && key !== "by" && key !== "limit") {
      return { error: `\`${key}\` is not a parameter of this route` };
    }
  }
  for (const key of ["month", "by", "limit"]) {
    if (params.getAll(key).length > 1) return { error: `\`${key}\` is given more than once` };
  }
  const by = CUTS.find((cut) => cut === params.get("by"));
  if (!by) return { error: "`by` is `day`, `kind`, `conversation` or `agent`" };
  const month = params.get("month") ?? utcMonth(now);
  if (!MONTH.test(month)) return { error: "`month` is `YYYY-MM`" };
  const text = params.get("limit");
  if (text === null) return { month, by, limit: undefined };
  const limit = /^[0-9]{1,9}$/.test(text) ? Number(text) : 0;
  if (limit < 1 || limit > MAX_LIMIT)
    return { error: `\`limit\` is a number from 1 to ${MAX_LIMIT}` };
  return { month, by, limit };
}

/** What a session holds for the breakdown, as `POST /__mock/my-usage-breakdown` sets it: the body, or `null`. */
export function parseBreakdowns(body: unknown): Record<string, MyUsageBreakdown> | null {
  if (typeof body !== "object" || body === null || Array.isArray(body)) return null;
  const answers = body as Record<string, MyUsageBreakdown>;
  for (const key of Object.keys(answers))
    if (!(CUTS as readonly string[]).includes(key)) return null;
  return answers;
}

/** The answer for a cut: the session's own for it, carrying the month asked and cut to `limit`, else no group. */
export function breakdownFor(
  answers: Record<string, MyUsageBreakdown>,
  query: { month: string; by: string; limit: number | undefined },
): MyUsageBreakdown {
  const own = answers[query.by];
  if (!own) return { month: query.month, by: query.by, groups: [], more: false };
  const limit = query.limit ?? 50;
  return {
    ...own,
    month: query.month,
    by: query.by,
    groups: own.groups.slice(0, limit),
    more: own.more || own.groups.length > limit,
  };
}
