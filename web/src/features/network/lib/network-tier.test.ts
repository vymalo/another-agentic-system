import { describe, expect, it } from "vitest";
import {
  defaultFor,
  NETWORK_INFO,
  NETWORK_KEY,
  NETWORK_PROP,
  NETWORK_TIER_URI,
  NETWORK_TIERS,
  offeredNetworkTiers,
  parseNetworkTier,
  parseOffer,
  shownNetworkTier,
} from "./network-tier";

describe("the network tier words (ADR 0062)", () => {
  it("are the three of the contract, lowest first, under the keys and the URI it names", () => {
    expect(NETWORK_TIERS).toEqual(["offline", "allow-list", "open"]);
    expect(NETWORK_TIER_URI).toBe("https://agents.vymalo.com/a2a/extensions/network-tier/v1");
    expect(NETWORK_PROP).toBe("vymalo.networkTier");
    expect(NETWORK_KEY).toBe("vymalo.networkTier");
    expect(Object.keys(NETWORK_INFO)).toEqual([...NETWORK_TIERS]);
  });

  it("a word is one of the three spelled exactly, and anything else is none", () => {
    for (const tier of NETWORK_TIERS) expect(parseNetworkTier(tier)).toBe(tier);
    for (const bad of [
      "Open",
      "allowlist",
      "",
      " open",
      "plan",
      1,
      null,
      undefined,
      ["open"],
      {},
    ]) {
      expect(parseNetworkTier(bad), JSON.stringify(bad)).toBeUndefined();
    }
  });
});

describe("what a card lists (parseOffer)", () => {
  it("reads the tiers lowest first whatever order the card has them in, the default and the cap", () => {
    expect(parseOffer({ tiers: ["open", "offline"], default: "open" })).toEqual({
      tiers: ["offline", "open"],
      default: "open",
    });
    expect(
      parseOffer({ tiers: ["offline", "open"], default: "open", maxNetworkTier: "allow-list" }),
    ).toEqual({ tiers: ["offline", "open"], default: "open", max: "allow-list" });
  });

  it("is nothing for anything the contract does not allow, so no chip is drawn", () => {
    for (const bad of [
      undefined,
      null,
      "open",
      ["open"],
      {},
      { tiers: [], default: "open" },
      { tiers: "open", default: "open" },
      { tiers: ["open", "open"], default: "open" },
      { tiers: ["open", "all"], default: "open" },
      { tiers: ["Open"], default: "Open" },
      { tiers: ["open"] },
      { tiers: ["open"], default: "offline" },
      { tiers: ["open"], default: "open", maxNetworkTier: "all" },
      { tiers: ["open"], default: "open", maxNetworkTier: null },
    ]) {
      expect(parseOffer(bad), JSON.stringify(bad)).toBeNull();
    }
  });
});

describe("what the person is offered and what runs without a pick", () => {
  const offer = { tiers: [...NETWORK_TIERS], default: "open" as const };

  it("is every tier the agent enforces, up to the highest the person's roles allow", () => {
    expect(offeredNetworkTiers(offer)).toEqual([...NETWORK_TIERS]);
    expect(offeredNetworkTiers({ ...offer, max: "allow-list" })).toEqual(["offline", "allow-list"]);
    expect(offeredNetworkTiers({ tiers: ["open"], default: "open", max: "offline" })).toEqual([]);
  });

  it("is the default, or the highest below it that the role allows and the card lists", () => {
    expect(defaultFor(offer, offeredNetworkTiers(offer))).toBe("open");
    expect(defaultFor(offer, offeredNetworkTiers({ ...offer, max: "allow-list" }))).toBe(
      "allow-list",
    );
    const skipping = { tiers: ["offline", "open"] as const, default: "open" as const };
    expect(defaultFor(skipping, offeredNetworkTiers({ ...skipping, max: "allow-list" }))).toBe(
      "offline",
    );
    // never above the default, however much the role allows
    const low = { tiers: [...NETWORK_TIERS], default: "offline" as const };
    expect(defaultFor(low, offeredNetworkTiers(low))).toBe("offline");
  });

  it("the chip shows the pick while it is offered, else what runs without one", () => {
    expect(shownNetworkTier(offer, [...NETWORK_TIERS], undefined)).toEqual({
      tier: "open",
      picked: false,
      capped: false,
    });
    expect(shownNetworkTier(offer, [...NETWORK_TIERS], "offline")).toEqual({
      tier: "offline",
      picked: true,
      capped: false,
    });
    expect(shownNetworkTier(offer, ["offline", "allow-list"], "open")).toEqual({
      tier: "allow-list",
      picked: false,
      capped: true,
    });
    expect(shownNetworkTier({ tiers: ["open"], default: "open" }, [], undefined)).toBeNull();
  });
});
