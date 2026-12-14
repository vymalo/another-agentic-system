/**
 * The mock's start of a team from a preset (ADR 0074, docs/api/team-dispatch-v1.md "Forming a team"):
 * `forwardedProps["vymalo.team"]` on the run that creates a thread is the id of one of the caller's own presets. A value that is
 * not a preset id is a 400, a preset that is not the caller's is a 404, and on a run that continues a thread it is ignored. The
 * thread is addressed to the preset's lead and its log gets one `team_formed`, a copy of the preset, in the commit of the first
 * message. It is a function of the request and of the caller's presets, with no I/O of its own (`server.ts` appends what it gives).
 */
import type { Team } from "./teams";
import type { Reply } from "./user-tools";

export const TEAM_PROP = "vymalo.team";

const ID = /^t-[a-z0-9]{12}$/;

export type Started = {
  /** The agent of the lead: where the thread is addressed. */
  agentId: string;
  /** The `data` of the `team_formed` event: a copy of the preset. */
  formed: Record<string, unknown>;
};

const problem = (status: number, detail: string): Reply => ({
  status,
  type: "application/problem+json",
  body: { title: status === 404 ? "Not Found" : "Bad Request", status, detail },
});

/** What the run asks, or the refusal. `undefined` when it asks for no team. */
export function teamOf(
  forwarded: unknown,
  presets: readonly Team[],
): Started | { refusal: Reply } | undefined {
  const props = typeof forwarded === "object" && forwarded !== null ? forwarded : {};
  const asked = (props as Record<string, unknown>)[TEAM_PROP];
  if (asked === undefined || asked === null) return undefined;
  if (typeof asked !== "string" || !ID.test(asked)) {
    return { refusal: problem(400, "vymalo.team must be the id of a team preset") };
  }
  const preset = presets.find((t) => t.id === asked);
  if (!preset) return { refusal: problem(404, "no such team preset") };
  const lead = preset.members.find((m) => m.name === preset.lead);
  if (!lead) return { refusal: problem(400, "the preset has no lead") };
  return {
    agentId: lead.target.agentId,
    formed: {
      lead: preset.lead,
      members: preset.members.map((m) => ({
        name: m.name,
        agentId: m.target.agentId,
        role: m.role,
        history: m.history ?? "agent-keeps",
      })),
      maxHandoffs: preset.maxHandoffs,
      handoffApproval: preset.handoffApproval,
      ...(preset.checkpoints ? { checkpoints: preset.checkpoints } : {}),
    },
  };
}
