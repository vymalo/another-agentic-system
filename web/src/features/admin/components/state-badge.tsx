import { Badge } from "@/components/ui/badge";
import type { AgentState } from "@/lib/platform/types";
import { cn } from "@/lib/utils";

const STATES: Record<AgentState, { label: string; tone: string }> = {
  ready: { label: "Ready", tone: "border-success/40 text-success" },
  saving: { label: "Saving", tone: "border-border text-muted-foreground" },
  degraded: { label: "Degraded", tone: "border-warning/40 text-warning" },
  blocked: { label: "Blocked", tone: "border-destructive/40 text-destructive" },
  suspended: { label: "Suspended", tone: "border-border text-muted-foreground" },
  deleting: { label: "Deleting", tone: "border-warning/40 text-warning" },
};

export function StateBadge({ state }: { state: AgentState }) {
  const { label, tone } = STATES[state] ?? { label: state, tone: "border-border" };
  return (
    <Badge variant="outline" className={cn(tone)}>
      <span className="sr-only">Status: </span>
      {label}
    </Badge>
  );
}
