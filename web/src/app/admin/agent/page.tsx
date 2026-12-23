import type { Metadata } from "next";
import { Suspense } from "react";
import { AdminArea } from "@/features/admin/components/admin-area";
import { AgentDetail } from "@/features/admin/components/agent-detail";

export const metadata: Metadata = { title: "Agent", robots: { index: false } };

/**
 * One agent (ADR 0045). The name is in the query (`/admin/agent?name=…`), so the export is one page,
 * `admin/agent.html`, and no static server needs a rewrite.
 */
export default function AgentPage() {
  return (
    <AdminArea>
      {/* the name is read from the address in the browser: the export has none */}
      <Suspense>
        <AgentDetail />
      </Suspense>
    </AdminArea>
  );
}
