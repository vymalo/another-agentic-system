/**
 * The network tier of a message (ADR 0062, docs/api/network-tier-v1.md): how much network what the
 * agent runs may reach for one message, one of three words. Pure, so the chip, the badge and the tests say the same
 * thing. The orchestrator enforces none of it (the agent does); it checks the shape, the person's role
 * cap and the agent's live card when the message is written.
 */

/** The A2A extension an agent lists when it keeps what it runs to the network tier a person picks (docs/api/network-tier-v1.md). */
export const NETWORK_TIER_URI = "https://agents.vymalo.com/a2a/extensions/network-tier/v1";

/** `forwardedProps["vymalo.networkTier"]` of a run that carries a message: one of the three words. */
export const NETWORK_PROP = "vymalo.networkTier";

/** `metadata["vymalo.networkTier"]` of a user message's `TEXT_MESSAGE_START`: the tier the message was sent under. */
export const NETWORK_KEY = "vymalo.networkTier";

/** The three tiers, ordered by how much network they give: later is more. */
export const NETWORK_TIERS = ["offline", "allow-list", "open"] as const;
export type NetworkTier = (typeof NETWORK_TIERS)[number];

/** A word that is one of the three, spelled exactly; anything else is no tier. */
export const parseNetworkTier = (value: unknown): NetworkTier | undefined =>
  typeof value === "string" ? NETWORK_TIERS.find((t) => t === value) : undefined;

/**
 * What the capabilities document says under the extension: the tiers the agent honours (lowest first),
 * its default, and `max`, the highest tier the person asking may use **of this agent** (the member
 * `maxNetworkTier`, over the roles that let them invoke it; undefined when no role of theirs caps it).
 */
export type NetworkOffer = {
  tiers: readonly NetworkTier[];
  default: NetworkTier;
  max?: NetworkTier;
};

/**
 * `custom[NETWORK_TIER_URI]` of the capabilities document, read as strictly as the contract has it:
 * `tiers` a non-empty list of the three words, each at most once, `default` one of them, and `maxNetworkTier`,
 * when there, one of the three. Anything else is no offer, so no chip: the orchestrator never puts a
 * malformed one there, and a client that got one fails closed.
 */
export function parseOffer(value: unknown): NetworkOffer | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null;
  const { tiers, default: preset, maxNetworkTier } = value as Record<string, unknown>;
  if (!Array.isArray(tiers) || tiers.length === 0) return null;
  const parsed: NetworkTier[] = [];
  for (const word of tiers) {
    const tier = parseNetworkTier(word);
    if (tier === undefined || parsed.includes(tier)) return null;
    parsed.push(tier);
  }
  const def = parseNetworkTier(preset);
  if (def === undefined || !parsed.includes(def)) return null;
  const max = maxNetworkTier === undefined ? undefined : parseNetworkTier(maxNetworkTier);
  if (maxNetworkTier !== undefined && max === undefined) return null;
  return {
    tiers: NETWORK_TIERS.filter((t) => parsed.includes(t)),
    default: def,
    ...(max === undefined ? {} : { max }),
  };
}

/**
 * The tiers the person is offered: the ones the agent honours, up to the highest their roles allow
 * **for this agent** (`max` of the offer, absent when no role caps it; not `maxNetworkTier` of `GET /api/me`,
 * which spans every agent and can be higher). A hint: the orchestrator checks the cap when the
 * message is written.
 */
export const offeredNetworkTiers = (offer: NetworkOffer): NetworkTier[] =>
  offer.tiers.filter(
    (t) => offer.max === undefined || NETWORK_TIERS.indexOf(t) <= NETWORK_TIERS.indexOf(offer.max),
  );

/** What a tier is called, how it is drawn and what it means in one line. */
export type NetworkInfo = {
  /** The name on the chip and in the menu. */
  label: string;
  /** One line: what the code the agent runs may reach under it. */
  description: string;
};

export const NETWORK_INFO: Record<NetworkTier, NetworkInfo> = {
  offline: { label: "No network", description: "What it runs reaches nothing" },
  "allow-list": { label: "Allowed sites", description: "Only the sites its operator allows" },
  open: { label: "Open network", description: "Any public site" },
};

/**
 * What the chip shows. The person's pick when they made one and it is still offered; else the tier the
 * message runs under when none is sent (`defaultFor`). `picked` is what is sent with each message:
 * nothing until the person picks.
 */
export type Shown = {
  /** The tier on the chip. */
  tier: NetworkTier;
  /** The person picked it (and it is sent); false: nothing is sent, and it is what runs without a pick. */
  picked: boolean;
  /**
   * Not picked, and below the agent's own default because the person's role allows no more: the
   * orchestrator runs their message under it (docs/api/network-tier-v1/7-the-orchestrator.md).
   */
  capped: boolean;
};

/**
 * The tier a message runs under when the person picks none, as the orchestrator decides it: the agent's
 * `default` when the person's roles do not hold it back, else the highest tier the agent offers that
 * the person may use and that is not above the default. Nothing when the agent offers no tier the
 * person may use (the orchestrator refuses the message: 422). `offered` is `offeredNetworkTiers(offer)`.
 */
export function defaultFor(
  offer: NetworkOffer,
  offered: readonly NetworkTier[],
): NetworkTier | undefined {
  const limit = NETWORK_TIERS.indexOf(offer.default);
  return offered.filter((t) => NETWORK_TIERS.indexOf(t) <= limit).at(-1);
}

/** What the chip shows, or null when the person may use no tier of this agent and has picked none. */
export function shownNetworkTier(
  offer: NetworkOffer,
  offered: readonly NetworkTier[],
  pick: NetworkTier | undefined,
): Shown | null {
  if (pick !== undefined && offered.includes(pick)) {
    return { tier: pick, picked: true, capped: false };
  }
  const resting = defaultFor(offer, offered);
  if (resting === undefined) return null;
  return { tier: resting, picked: false, capped: resting !== offer.default };
}
