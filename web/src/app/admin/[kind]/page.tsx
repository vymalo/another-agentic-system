import type { Metadata } from "next";
import { Suspense } from "react";
import { AdminArea } from "@/features/admin/components/admin-area";
import { SharedSection } from "@/features/admin/components/shared-section";
import { SHARED_KINDS, sharedKind } from "@/features/admin/lib/kinds";

/** One exported page for each shared kind (`admin/models.html`, …); no other value of `kind` has one. */
export const generateStaticParams = () => SHARED_KINDS.map(({ slug }) => ({ kind: slug }));
export const dynamicParams = false;

type Props = { params: Promise<{ kind: string }> };

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  return { title: sharedKind((await params).kind)?.label, robots: { index: false } };
}

/** The shared kinds of the admin area (ADR 0045). `?name=` is one object, so no static server needs a rewrite. */
export default async function SharedPage({ params }: Props) {
  const { kind } = await params;
  return (
    <AdminArea section={kind}>
      {/* the name is read from the address in the browser: the export has none */}
      <Suspense>
        <SharedSection slug={kind} />
      </Suspense>
    </AdminArea>
  );
}
