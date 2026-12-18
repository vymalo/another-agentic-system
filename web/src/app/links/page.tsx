import type { Metadata } from "next";
import { LinksPage } from "@/features/links/components/links-page";
import { SignInGate } from "@/features/session/components/sign-in-screen";

export const metadata: Metadata = { title: "Linked accounts", robots: { index: false } };

/**
 * A person's linked accounts (ADR 0064): the GitHub account the agent may know them by, with a way to link and to unlink. One
 * exported page, `links.html`, which the static server answers for `/links`. It is also the page the browser comes back to
 * from GitHub (the deployment lists `<origin>/links` in `links.github.redirectUris`), where it finishes the link.
 */
export default function Links() {
  return (
    <SignInGate>
      <LinksPage />
    </SignInGate>
  );
}
