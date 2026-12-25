"use client";

import {
  ChevronDownIcon,
  GlobeIcon,
  ListChecksIcon,
  type LucideIcon,
  WifiOffIcon,
} from "lucide-react";
import { useState } from "react";
import { Hint } from "@/components/hint";
import { InlineStatus } from "@/components/inline-status";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import type { AgentCapabilities } from "@/features/agents/hooks/use-agent-capabilities";
import type { NetworkView } from "../hooks/use-network-tier";
import { defaultFor, NETWORK_INFO, type NetworkTier, parseNetworkTier } from "../lib/network-tier";

/** The icon of each tier. */
export const NETWORK_ICON: Record<NetworkTier, LucideIcon> = {
  offline: WifiOffIcon,
  "allow-list": ListChecksIcon,
  open: GlobeIcon,
};

type Props = {
  view: NetworkView;
  /** The agent's card, read live: opening the menu reads it again. */
  capabilities: AgentCapabilities;
  /** Who works under the tier ("Adam"), for the words of the menu. */
  agentName: string;
};

/**
 * The network tier chip, beside the access tier's in the composer's toolbar (ADR 0062,
 * docs/api/network-tier-v1/8-roles-and-the-web.md): how much network what the agent runs may reach for
 * the message, and a menu of the tiers it enforces, up to what the person's roles allow.
 *
 * It is drawn **only** while the selected agent's card lists the extension: nothing otherwise, no
 * disabled control and no placeholder. Until the person picks, it shows what the message runs under
 * without a pick, says so ("default") and sends nothing; a pick is sent with every message of the
 * thread. The menu is Radix's, as the access tier's is: arrows move, Enter picks, Escape closes.
 */
export function NetworkChip({ view, capabilities, agentName }: Props) {
  const [menuOpen, setMenuOpen] = useState(false);
  const { shown, offer } = view;
  if (!shown || !offer) return null;
  const info = NETWORK_INFO[shown.tier];
  const Icon = NETWORK_ICON[shown.tier];
  const resting = defaultFor(offer, view.offered);
  const unpicked = shown.capped ? " (the most your role allows)" : " (the agent's default)";
  const name = `Network: ${info.label}${shown.picked ? "" : unpicked}`;
  return (
    <DropdownMenu
      modal={false}
      onOpenChange={(open) => {
        setMenuOpen(open);
        // the agent's card is read again each time the menu opens: it is never cached
        if (open) capabilities.refresh();
      }}
    >
      <Hint
        label={
          <span>
            {info.label}: {info.description}
            {shown.picked ? "" : shown.capped ? " (the most your role allows)" : " (the default)"}
          </span>
        }
        side="top"
        suppressed={menuOpen}
      >
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            aria-label={name}
            data-slot="network-chip"
            data-tier={shown.tier}
            data-picked={shown.picked}
            className="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-full px-2.5 text-[0.8125rem] text-muted-foreground outline-none hover:bg-muted hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
          >
            <Icon aria-hidden="true" className="size-4" />
            <span>{info.label}</span>
            {shown.picked ? null : (
              <span data-slot="network-default" className="text-xs">
                default
              </span>
            )}
            <ChevronDownIcon aria-hidden="true" className="size-3.5 opacity-70" />
          </button>
        </DropdownMenuTrigger>
      </Hint>
      <DropdownMenuContent
        align="start"
        side="top"
        className="max-h-(--radix-dropdown-menu-content-available-height) w-[min(21rem,calc(100vw-1rem))] overflow-y-auto p-1.5"
      >
        <DropdownMenuLabel aria-hidden="true">
          What {agentName} may reach on the network
        </DropdownMenuLabel>
        <DropdownMenuRadioGroup
          value={shown.picked ? shown.tier : ""}
          onValueChange={(value) => {
            const tier = parseNetworkTier(value);
            if (tier !== undefined) view.pick(tier);
          }}
        >
          {view.offered.map((tier) => (
            <NetworkItem key={tier} tier={tier} isDefault={tier === resting} />
          ))}
        </DropdownMenuRadioGroup>
        <DropdownMenuSeparator />
        <p
          data-slot="network-hint"
          className="px-2.5 py-1.5 text-xs leading-4 text-muted-foreground"
        >
          {shown.picked
            ? "Sent with each message of this chat."
            : shown.capped
              ? `Until you pick one, ${agentName} works under ${NETWORK_INFO[shown.tier].label}, the most your role allows.`
              : `Until you pick one, ${agentName} works under its default, ${NETWORK_INFO[offer.default].label}.`}
        </p>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

function NetworkItem({ tier, isDefault }: { tier: NetworkTier; isDefault: boolean }) {
  const info = NETWORK_INFO[tier];
  const Icon = NETWORK_ICON[tier];
  return (
    <DropdownMenuRadioItem
      value={tier}
      textValue={info.label}
      data-slot="network-item"
      data-tier={tier}
    >
      <Icon aria-hidden="true" className="mt-0.5 size-5 shrink-0 text-muted-foreground" />
      <span className="flex min-w-0 flex-col gap-0.5">
        <span className="text-sm leading-5 font-medium">
          {info.label}
          {isDefault ? (
            <span className="ms-1.5 text-xs font-normal text-muted-foreground">default</span>
          ) : null}
        </span>
        <span className="text-xs leading-4 text-muted-foreground">{info.description}</span>
      </span>
    </DropdownMenuRadioItem>
  );
}

/**
 * Said under the composer when a tier the person had picked is not offered any more (the agent changed
 * the tiers it honours, or the person's cap went down): it was forgotten, and the agent's default applies.
 */
export function NetworkNotice({ view, agentName }: { view: NetworkView; agentName: string }) {
  const { forgotten, offer, shown } = view;
  if (forgotten === null || offer === null || shown === null) return null;
  return (
    <InlineStatus tone="warning" role="status" action={{ label: "Dismiss", onClick: view.dismiss }}>
      <span data-slot="network-notice">
        Your earlier choice, {NETWORK_INFO[forgotten].label}, is not offered any more. {agentName}{" "}
        works under {shown.capped ? "" : "its default, "}
        {NETWORK_INFO[shown.tier].label}
        {shown.capped ? ", the most your role allows" : ""}.
      </span>
    </InlineStatus>
  );
}
