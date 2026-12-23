"use client";

import { Refine } from "@refinedev/core";
import { ArrowLeftIcon } from "lucide-react";
import Link from "next/link";
import { type ReactNode, useEffect, useState } from "react";
import NotFound from "@/app/not-found";
import { Button } from "@/components/ui/button";
import { SignInGate } from "@/features/session/components/sign-in-screen";
import { runtimeReady } from "@/lib/runtime-config";
import { platformAccessProvider } from "../lib/access-provider";
import { platformDataProvider } from "../lib/data-provider";
import { SHARED_KINDS } from "../lib/kinds";
import { AdminNav } from "./admin-nav";

const RESOURCES = ["agents", ...SHARED_KINDS.map((k) => k.slug)].map((name) => ({ name }));

/*
 * Refine, headless: the data and access layer only. Its telemetry (a request to Refine's own server) is off, and
 * no devtools provider is mounted. A failed read is not retried by itself: the screen says why and offers to.
 */
const OPTIONS = {
  disableTelemetry: true,
  disableRouteChangeHandler: true,
  reactQuery: { clientConfig: { defaultOptions: { queries: { retry: false } } } },
};

function AdminShell({ section, children }: { section: string; children: ReactNode }) {
  return (
    <Refine
      dataProvider={platformDataProvider}
      accessControlProvider={platformAccessProvider}
      resources={RESOURCES}
      options={OPTIONS}
    >
      <main className="mx-auto flex min-h-dvh w-full max-w-3xl flex-col gap-6 px-4 py-6 md:px-6">
        <header className="flex flex-col gap-4">
          <Button asChild variant="ghost" size="sm" className="-ms-2 self-start">
            <Link href="/">
              <ArrowLeftIcon aria-hidden="true" />
              Back to chat
            </Link>
          </Button>
          <h1 className="text-[1.75rem] leading-tight font-medium tracking-tight">Admin</h1>
          <AdminNav section={section} />
        </header>
        {children}
      </main>
    </Refine>
  );
}

/**
 * A page of the admin area (ADR 0045). With no `platformApiUrl` there is no such page and nothing is asked. The export is one static
 * page, so this is decided in the browser, once the runtime configuration is in.
 */
export function AdminArea({
  section = "agents",
  children,
}: {
  section?: string;
  children: ReactNode;
}) {
  const [on, setOn] = useState<boolean | null>(null);
  useEffect(() => {
    let live = true;
    void runtimeReady().then(({ platformApiUrl }) => {
      if (live) setOn(platformApiUrl !== undefined);
    });
    return () => {
      live = false;
    };
  }, []);
  if (on === null) return null;
  if (!on) return <NotFound />;
  return (
    <SignInGate>
      <AdminShell section={section}>{children}</AdminShell>
    </SignInGate>
  );
}
