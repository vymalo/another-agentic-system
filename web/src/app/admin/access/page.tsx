import type { Metadata } from "next";
import { Suspense } from "react";
import { AccessSection } from "@/features/admin/access/access-section";
import { AdminArea } from "@/features/admin/components/admin-area";

export const metadata: Metadata = { title: "Access", robots: { index: false } };

/** Who may use which agent (ADR 0045). `?agent=` is one agent, so no static server needs a rewrite. */
export default function AccessPage() {
  return (
    <AdminArea section="access">
      {/* the name is read from the address in the browser: the export has none */}
      <Suspense>
        <AccessSection />
      </Suspense>
    </AdminArea>
  );
}
