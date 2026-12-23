import type { Metadata } from "next";
import { AdminArea } from "@/features/admin/components/admin-area";
import { AgentsList } from "@/features/admin/components/agents-list";

export const metadata: Metadata = { title: "Admin", robots: { index: false } };

/** The admin area (ADR 0045): one exported page, `admin.html`, served for `/admin` by the static server's `try_files`. */
export default function Admin() {
  return (
    <AdminArea>
      <AgentsList />
    </AdminArea>
  );
}
