import type { Metadata } from "next";
import { Deployment } from "@/features/admin/access/deployment";
import { AdminArea } from "@/features/admin/components/admin-area";

export const metadata: Metadata = { title: "Deployment", robots: { index: false } };

/** What this platform deployment offers (ADR 0045). */
export default function DeploymentPage() {
  return (
    <AdminArea section="deployment">
      <Deployment />
    </AdminArea>
  );
}
