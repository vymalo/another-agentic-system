// @vitest-environment jsdom
import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import type { AgentCapabilities } from "@/features/agents/hooks/use-agent-capabilities";
import { NETWORK_TIER_URI, type NetworkTier } from "../lib/network-tier";
import { readPick, writePick } from "../lib/pick";
import { useNetworkTier } from "./use-network-tier";

afterEach(() => {
  cleanup();
  window.localStorage.clear();
});

const ALL = { tiers: ["offline", "allow-list", "open"], default: "open" };

/** The capabilities of an agent whose card lists `entry` under the extension (`undefined`: it lists nothing). */
const ready = (entry?: unknown): AgentCapabilities => ({
  status: "ready",
  supports: (uri) => uri === NETWORK_TIER_URI && entry !== undefined,
  entry: (uri) => (uri === NETWORK_TIER_URI ? entry : undefined),
  refresh: () => {},
});
const unreadable: AgentCapabilities = {
  status: "unreadable",
  supports: () => null,
  refresh: () => {},
};
const unknown: AgentCapabilities = { status: "unknown", supports: () => null, refresh: () => {} };

type Props = { threadId: string | null; capabilities: AgentCapabilities };
const mount = (initial: Props) =>
  renderHook((p: Props) => useNetworkTier(p), { initialProps: initial });

/** The card's offer with the person's cap on this agent beside it, as the capabilities document has it. */
const capped = (cap: NetworkTier, entry: object = ALL) => ready({ ...entry, maxNetworkTier: cap });

describe("useNetworkTier: the chip exists only for an agent whose card lists the extension", () => {
  it("has no offer, no chip and nothing to send for a card that lists nothing, badly, or cannot be read", () => {
    for (const capabilities of [
      ready(undefined),
      ready({ tiers: [], default: "offline" }),
      ready({ tiers: ["offline"], default: "open" }),
      unreadable,
      unknown,
    ]) {
      const { result } = mount({ threadId: "t-1", capabilities });
      expect(result.current.offer).toBeNull();
      expect(result.current.shown).toBeNull();
      expect(result.current.send).toBeUndefined();
      expect(result.current.offered).toEqual([]);
    }
  });

  it("shows the card's default and sends nothing until the person picks", () => {
    const { result } = mount({ threadId: "t-1", capabilities: ready(ALL) });
    expect(result.current.offered).toEqual(["offline", "allow-list", "open"]);
    expect(result.current.shown).toEqual({ tier: "open", picked: false, capped: false });
    expect(result.current.send).toBeUndefined();
  });

  it("is capped by the person's role: only the tiers up to the cap are offered", () => {
    const { result } = mount({ threadId: "t-1", capabilities: capped("allow-list") });
    expect(result.current.offered).toEqual(["offline", "allow-list"]);
  });

  it("follows the cap of the selected agent: the same person is capped on one and not on another", () => {
    const { result, rerender } = mount({ threadId: null, capabilities: capped("offline") });
    expect(result.current.offered).toEqual(["offline"]);
    expect(result.current.shown).toEqual({ tier: "offline", picked: false, capped: true });
    // another agent, where no role of theirs caps them: the whole offer, at the agent's default
    rerender({ threadId: null, capabilities: ready(ALL) });
    expect(result.current.offered).toEqual(["offline", "allow-list", "open"]);
    expect(result.current.shown).toEqual({ tier: "open", picked: false, capped: false });
  });

  it("shows nothing for a document whose cap is not one of the three", () => {
    const { result } = mount({
      threadId: "t-1",
      capabilities: ready({ ...ALL, maxNetworkTier: "everything" }),
    });
    expect(result.current.offer).toBeNull();
    expect(result.current.shown).toBeNull();
  });

  it("shows a capped person the tier their message runs under, not the agent's default, and sends nothing", () => {
    // the cap is `allow-list` and the agent works under `open`: the orchestrator runs the message at `allow-list`
    const { result } = mount({ threadId: "t-1", capabilities: capped("allow-list") });
    expect(result.current.shown).toEqual({ tier: "allow-list", picked: false, capped: true });
    expect(result.current.send).toBeUndefined();
  });

  it("shows nothing to a person who may use no tier of the agent", () => {
    const { result } = mount({
      threadId: "t-1",
      capabilities: capped("allow-list", { tiers: ["open"], default: "open" }),
    });
    expect(result.current.offered).toEqual([]);
    expect(result.current.shown).toBeNull();
  });
});

describe("useNetworkTier: a pick", () => {
  it("is sent from then on, shown as picked, and remembered for the thread", () => {
    const { result } = mount({ threadId: "t-1", capabilities: ready(ALL) });
    act(() => result.current.pick("offline"));
    expect(result.current.send).toBe("offline");
    expect(result.current.shown).toEqual({ tier: "offline", picked: true, capped: false });
    expect(readPick("t-1")).toBe("offline");
    expect(readPick("t-2")).toBeUndefined();
  });

  it("comes back with the thread: a page that opens it again has the pick", () => {
    writePick("t-1", "open");
    const { result } = mount({ threadId: "t-1", capabilities: ready(ALL) });
    expect(result.current.send).toBe("open");
    expect(result.current.shown).toEqual({ tier: "open", picked: true, capped: false });
  });

  it("on a new chat is kept in memory and becomes the new thread's once it is created", () => {
    const { result } = mount({ threadId: null, capabilities: ready(ALL) });
    act(() => result.current.pick("allow-list"));
    expect(result.current.send).toBe("allow-list");
    expect(window.localStorage.length).toBe(0);
    act(() => result.current.created("t-new"));
    expect(readPick("t-new")).toBe("allow-list");
  });

  it("created with no pick writes nothing", () => {
    const { result } = mount({ threadId: null, capabilities: ready(ALL) });
    act(() => result.current.created("t-new"));
    expect(readPick("t-new")).toBeUndefined();
  });
});

describe("useNetworkTier: a pick that is not offered any more is forgotten, and said once", () => {
  it("when the agent stops listing the tier", () => {
    writePick("t-1", "open");
    const { result, rerender } = mount({ threadId: "t-1", capabilities: ready(ALL) });
    expect(result.current.send).toBe("open");
    rerender({
      threadId: "t-1",
      capabilities: ready({ tiers: ["offline", "allow-list"], default: "allow-list" }),
    });
    expect(result.current.send).toBeUndefined();
    expect(result.current.forgotten).toBe("open");
    expect(result.current.shown).toEqual({ tier: "allow-list", picked: false, capped: false });
    expect(readPick("t-1")).toBeUndefined();
    act(() => result.current.dismiss());
    expect(result.current.forgotten).toBeNull();
  });

  it("when the person's cap goes below it", () => {
    writePick("t-1", "open");
    const { result, rerender } = mount({ threadId: "t-1", capabilities: ready(ALL) });
    rerender({ threadId: "t-1", capabilities: capped("allow-list") });
    expect(result.current.send).toBeUndefined();
    expect(result.current.forgotten).toBe("open");
  });

  it("says nothing for an agent that lists no tier at all (there is no chip to say it in)", () => {
    writePick("t-1", "offline");
    const { result } = mount({ threadId: "t-1", capabilities: ready(undefined) });
    expect(result.current.send).toBeUndefined();
    expect(result.current.forgotten).toBeNull();
  });

  it("a card that has not been read, or cannot be, does not unsay the pick: the message goes with it", () => {
    // dropping it would run the agent under its default, with more network than the person chose; the
    // orchestrator reads the card itself, sends the tier or refuses the message
    writePick("t-1", "offline");
    const { result, rerender } = mount({ threadId: "t-1", capabilities: unknown });
    expect(result.current.send).toBe("offline");
    expect(result.current.shown).toBeNull();
    expect(readPick("t-1")).toBe("offline");
    rerender({ threadId: "t-1", capabilities: ready(ALL) });
    expect(result.current.send).toBe("offline");
    rerender({ threadId: "t-1", capabilities: unreadable });
    expect(result.current.send).toBe("offline");
    expect(result.current.forgotten).toBeNull();
    expect(readPick("t-1")).toBe("offline");
  });

  it("no pick is still nothing to send while the card is unknown", () => {
    const { result } = mount({ threadId: "t-1", capabilities: unknown });
    expect(result.current.send).toBeUndefined();
  });

  it("a card that is read and no longer offers the pick sends nothing", () => {
    writePick("t-1", "open");
    const { result } = mount({
      threadId: "t-1",
      capabilities: ready({ tiers: ["offline"], default: "offline" }),
    });
    expect(result.current.send).toBeUndefined();
  });
});
