"use client";

import { useAuiState } from "@assistant-ui/react";
import { createContext, type ReactNode, useContext, useSyncExternalStore } from "react";
import { Hint } from "@/components/hint";
import type { SentTiers } from "@/features/tier/lib/sent";
import { NETWORK_INFO, type NetworkTier, parseNetworkTier } from "../lib/network-tier";
import { NETWORK_ICON } from "./network-chip";

const Context = createContext<SentTiers<NetworkTier> | null>(null);

/** What a bubble needs to say the tier of a message this page sent (by message id). */
export function NetworkTiersProvider({
  store,
  children,
}: {
  store: SentTiers<NetworkTier>;
  children: ReactNode;
}) {
  return <Context.Provider value={store}>{children}</Context.Provider>;
}

const NO_SUBSCRIBE = () => () => {};
const ZERO = () => 0;

/**
 * The tier of the user message being drawn: the one the log carried (`metadata.custom.tier`, a reload or
 * another tab), else the one this page sent it under (the stream does not echo a message to the run that
 * sent it). Anything but one of the three words is no tier.
 */
export function useMessageNetworkTier(): NetworkTier | undefined {
  const store = useContext(Context);
  const id = useAuiState((s) => s.message.id);
  const custom = useAuiState((s) => s.message.metadata?.custom?.networkTier);
  useSyncExternalStore(
    store?.subscribe ?? NO_SUBSCRIBE,
    store?.getVersion ?? ZERO,
    store?.getVersion ?? ZERO,
  );
  return parseNetworkTier(custom) ?? store?.of(id);
}

/** A small badge with the tier an agent that keeps to one worked under for a message; nothing for a message that named none. */
export function NetworkBadge({ tier }: { tier: NetworkTier }) {
  const info = NETWORK_INFO[tier];
  const Icon = NETWORK_ICON[tier];
  return (
    <Hint label={`${info.label}: ${info.description}`} side="bottom">
      <span
        data-slot="network-badge"
        data-tier={tier}
        className="mt-1 inline-flex h-5 items-center gap-1 self-end rounded-full bg-muted px-1.5 text-xs leading-4 text-muted-foreground"
      >
        <Icon aria-hidden="true" className="size-3" />
        <span>
          <span className="sr-only">Sent under the network tier </span>
          {info.label}
        </span>
      </span>
    </Hint>
  );
}

/** The badge of the message being drawn, when it was sent under a tier. */
export function MessageNetworkBadge() {
  const tier = useMessageNetworkTier();
  return tier === undefined ? null : <NetworkBadge tier={tier} />;
}
