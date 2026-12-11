import type { Metadata } from "next";
import { SignInGate } from "@/features/session/components/sign-in-screen";
import { TeamsPage } from "@/features/teams/components/teams-page";

export const metadata: Metadata = { title: "My teams", robots: { index: false } };

/**
 * A person's team presets (ADR 0074, issue #377). One exported page, `teams.html`, which the static server answers for
 * `/teams` by its own `try_files {path} {path}.html`. The page holds no data: it reads `GET /api/teams` with the
 * person's own session.
 */
export default function Teams() {
  return (
    <SignInGate>
      <TeamsPage />
    </SignInGate>
  );
}
