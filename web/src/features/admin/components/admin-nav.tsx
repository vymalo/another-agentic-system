"use client";

import { useCan } from "@refinedev/core";
import Link from "next/link";
import { cn } from "@/lib/utils";
import { SHARED_KINDS } from "../lib/kinds";

const SECTIONS = [
  { slug: "agents", label: "Agents", href: "/admin" },
  ...SHARED_KINDS.map(({ slug, label }) => ({ slug, label, href: `/admin/${slug}` })),
  { slug: "access", label: "Access", href: "/admin/access" },
  { slug: "deployment", label: "Deployment", href: "/admin/deployment" },
];

/** The sections of the admin area, for a person who may read them. The links wrap: a phone never scrolls sideways. */
export function AdminNav({ section }: { section: string }) {
  const access = useCan({ resource: "agents", action: "list" });
  if (!access.data?.can) return null;
  return (
    <nav aria-label="Admin sections">
      <ul className="flex flex-wrap gap-x-4 gap-y-1 border-b pb-2 text-sm">
        {SECTIONS.map(({ slug, label, href }) => (
          <li key={slug}>
            <Link
              href={href}
              prefetch={false}
              aria-current={slug === section ? "page" : undefined}
              className={cn(
                "inline-block py-0.5 no-underline hover:underline",
                slug === section ? "font-medium text-foreground" : "text-muted-foreground",
              )}
            >
              {label}
            </Link>
          </li>
        ))}
      </ul>
    </nav>
  );
}
