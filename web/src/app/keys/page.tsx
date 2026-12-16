import type { Metadata } from "next";
import { KeysPage } from "@/features/keys/components/keys-page";
import { SignInGate } from "@/features/session/components/sign-in-screen";

export const metadata: Metadata = { title: "My API keys", robots: { index: false } };

/**
 * A person's API keys (ADR 0083, Q184): what each may do, when it ends, and a way to revoke it. One exported page,
 * `keys.html`, which the static server answers for `/keys`. The page holds no data: it reads `GET /api/me/api-keys` with the
 * person's own session. A key is made in a chat, by the key card an agent asks for; this page never shows or makes one.
 */
export default function Keys() {
  return (
    <SignInGate>
      <KeysPage />
    </SignInGate>
  );
}
