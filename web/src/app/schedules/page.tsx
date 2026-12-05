import type { Metadata } from "next";
import { SchedulesPage } from "@/features/schedules/components/schedules-page";
import { SignInGate } from "@/features/session/components/sign-in-screen";

export const metadata: Metadata = { title: "My schedules", robots: { index: false } };

/**
 * A person's schedules (issue #414). One exported page, `schedules.html`, which the static server answers for
 * `/schedules` by its own `try_files {path} {path}.html` (no shell and no rewrite: `lib/static-routes.ts` maps it to
 * itself). The page holds no data: it reads `GET /api/schedules` with the person's own session.
 */
export default function Schedules() {
  return (
    <SignInGate>
      <SchedulesPage />
    </SignInGate>
  );
}
