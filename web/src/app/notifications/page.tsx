import type { Metadata } from "next";
import { NotificationsPage } from "@/features/notifications/components/notifications-page";
import { SignInGate } from "@/features/session/components/sign-in-screen";

export const metadata: Metadata = { title: "Notifications", robots: { index: false } };

/**
 * A person's notifications (ADR 0077, issue #384): this browser as a push device, and what to be told about. One exported
 * page, `notifications.html`, which the static server answers for `/notifications` by `try_files {path} {path}.html`
 * (`lib/static-routes.ts` maps it to itself).
 */
export default function Notifications() {
  return (
    <SignInGate>
      <NotificationsPage />
    </SignInGate>
  );
}
