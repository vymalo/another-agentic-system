// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AgentCapabilities } from "@/features/agents/hooks/use-agent-capabilities";
import type { NetworkView } from "../hooks/use-network-tier";
import {
  NETWORK_TIERS,
  type NetworkOffer,
  type NetworkTier,
  shownNetworkTier,
} from "../lib/network-tier";
import { NetworkChip, NetworkNotice } from "./network-chip";

afterEach(cleanup);

// Radix measures its popper content; jsdom has no layout
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

const capabilities = (refresh = vi.fn()): AgentCapabilities => ({
  status: "ready",
  supports: () => true,
  refresh,
});

/** A view of an agent that honours `tiers` (default `open`), the person's cap `max`, and their `pick`. */
function view(
  over: {
    tiers?: NetworkTier[];
    max?: NetworkTier;
    pick?: NetworkTier;
    forgotten?: NetworkTier | null;
  } = {},
): NetworkView & { picked: ReturnType<typeof vi.fn> } {
  const offer: NetworkOffer = { tiers: over.tiers ?? [...NETWORK_TIERS], default: "open" };
  const limit = over.max === undefined ? NETWORK_TIERS.length : NETWORK_TIERS.indexOf(over.max) + 1;
  const offered = offer.tiers.filter((t) => NETWORK_TIERS.indexOf(t) < limit);
  const picked = vi.fn();
  return {
    offer,
    offered,
    shown: shownNetworkTier(offer, offered, over.pick),
    send: over.pick,
    pick: picked,
    forgotten: over.forgotten ?? null,
    dismiss: vi.fn(),
    created: vi.fn(),
    picked,
  };
}

const chip = () => screen.getByRole("button", { name: /^Network:/ });
function open() {
  chip().focus();
  fireEvent.keyDown(chip(), { key: "Enter" });
  return screen.findByRole("menu");
}

describe("NetworkChip", () => {
  it("is nothing without an offer: no control, no placeholder", () => {
    const none: NetworkView = { ...view(), offer: null, offered: [], shown: null, send: undefined };
    const { container } = render(
      <NetworkChip view={none} capabilities={capabilities()} agentName="Adam" />,
    );
    expect(container.textContent).toBe("");
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("shows the agent's default and says so until the person picks", () => {
    render(<NetworkChip view={view()} capabilities={capabilities()} agentName="Adam" />);
    const button = chip();
    expect(button.getAttribute("aria-label")).toBe("Network: Open network (the agent's default)");
    expect(button.getAttribute("data-tier")).toBe("open");
    expect(button.getAttribute("data-picked")).toBe("false");
    expect(button.textContent).toContain("Open network");
    expect(button.textContent).toContain("default");
    expect(button.getAttribute("aria-haspopup")).toBe("menu");
  });

  it("shows a capped person the tier their message runs under, and says why", async () => {
    // the cap is `allow-list` and the agent works under `open`: the orchestrator runs the message at `allow-list`
    render(
      <NetworkChip
        view={view({ max: "allow-list" })}
        capabilities={capabilities()}
        agentName="Adam"
      />,
    );
    expect(chip().getAttribute("aria-label")).toBe(
      "Network: Allowed sites (the most your role allows)",
    );
    expect(chip().getAttribute("data-tier")).toBe("allow-list");
    expect(chip().getAttribute("data-picked")).toBe("false");
    const menu = await open();
    const said = (tier: NetworkTier) =>
      within(menu)
        .getAllByRole("menuitemradio")
        .find((i) => i.getAttribute("data-tier") === tier)?.textContent ?? "";
    // the default marked is the one that runs, not the agent's own, which this person may not use
    expect(said("allow-list")).toContain("default");
    expect(said("offline")).not.toContain("default");
    expect(screen.getByText(/the most your role allows\./).textContent).toBe(
      "Until you pick one, Adam works under Allowed sites, the most your role allows.",
    );
  });

  it("is nothing for a person who may use no tier of the agent", () => {
    const none: NetworkView = { ...view({ tiers: ["open"], max: "allow-list" }) };
    const { container } = render(
      <NetworkChip view={none} capabilities={capabilities()} agentName="Adam" />,
    );
    expect(none.shown).toBeNull();
    expect(container.textContent).toBe("");
  });

  it("shows the pick, without the word default, once there is one", () => {
    render(
      <NetworkChip
        view={view({ pick: "offline" })}
        capabilities={capabilities()}
        agentName="Adam"
      />,
    );
    expect(chip().getAttribute("aria-label")).toBe("Network: No network");
    expect(chip().getAttribute("data-picked")).toBe("true");
    expect(chip().textContent).not.toContain("default");
  });

  it("lists the tiers the agent honours, each with its icon and its line, the default marked", async () => {
    render(<NetworkChip view={view()} capabilities={capabilities()} agentName="Adam" />);
    const menu = await open();
    const items = within(menu).getAllByRole("menuitemradio");
    expect(items.map((i) => i.getAttribute("data-tier"))).toEqual([...NETWORK_TIERS]);
    const said = (tier: NetworkTier) =>
      within(menu)
        .getAllByRole("menuitemradio")
        .find((i) => i.getAttribute("data-tier") === tier)?.textContent ?? "";
    expect(said("offline")).toContain("reaches nothing");
    expect(said("allow-list")).toContain("Only the sites its operator allows");
    expect(said("open")).toContain("Any public site");
    // the default is marked in words, the others are not
    expect(said("open")).toContain("default");
    expect(said("offline")).not.toContain("default");
    // icons are decoration: the name of each item is its words
    for (const item of items)
      expect(item.querySelector("svg")?.getAttribute("aria-hidden")).toBe("true");
  });

  it("offers only what the person's role allows", async () => {
    render(
      <NetworkChip
        view={view({ max: "allow-list" })}
        capabilities={capabilities()}
        agentName="Adam"
      />,
    );
    const menu = await open();
    expect(
      within(menu)
        .getAllByRole("menuitemradio")
        .map((i) => i.getAttribute("data-tier")),
    ).toEqual(["offline", "allow-list"]);
  });

  it("picks a tier: choosing an item hands that tier to the view", async () => {
    const v = view();
    render(<NetworkChip view={v} capabilities={capabilities()} agentName="Adam" />);
    const menu = await open();
    const item = within(menu).getByRole("menuitemradio", { name: /No network/ });
    fireEvent.click(item);
    expect(v.picked).toHaveBeenCalledWith("offline");
  });

  it("reads the card again each time the menu opens", async () => {
    const refresh = vi.fn();
    render(<NetworkChip view={view()} capabilities={capabilities(refresh)} agentName="Adam" />);
    expect(refresh).not.toHaveBeenCalled();
    await open();
    expect(refresh).toHaveBeenCalledTimes(1);
  });
});

describe("NetworkNotice", () => {
  it("says a pick that was forgotten, and the default that applies", () => {
    const v = view({ forgotten: "open" });
    render(<NetworkNotice view={v} agentName="Adam" />);
    expect(screen.getByRole("status").textContent).toContain(
      "Your earlier choice, Open network, is not offered any more. Adam works under its default, Open network.",
    );
    fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(v.dismiss).toHaveBeenCalled();
  });

  it("says the tier a capped person's message runs under instead", () => {
    render(
      <NetworkNotice view={view({ forgotten: "open", max: "allow-list" })} agentName="Adam" />,
    );
    expect(screen.getByRole("status").textContent).toContain(
      "Your earlier choice, Open network, is not offered any more. Adam works under Allowed sites, the most your role allows.",
    );
  });

  it("is nothing when nothing was forgotten", () => {
    const { container } = render(<NetworkNotice view={view()} agentName="Adam" />);
    expect(container.textContent).toBe("");
  });
});
