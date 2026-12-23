"use client";

import { useCan } from "@refinedev/core";
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { LoadingStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { PERMISSION_AGENTS_READ } from "@/lib/platform/client";
import { EditPage } from "../edit/edit-page";
import { sharedTarget } from "../edit/shared-target";
import { sharedKind } from "../lib/kinds";
import { NoAccess, PlatformProblem } from "./platform-problem";
import { SharedDetail } from "./shared-detail";
import { SharedList } from "./shared-list";

/** `/admin/<kind>` lists a shared kind; `?name=` shows one of them. Both for a person who may read agents. */
export function SharedSection({ slug }: { slug: string }) {
  const kind = sharedKind(slug);
  const params = useSearchParams();
  const name = params.get("name");
  const access = useCan({ resource: slug, action: name === null ? "list" : "show" });
  // a hint for the screen: the Platform API decides every write
  const create = useCan({ resource: slug, action: "edit" });
  const mayCreate = create.data?.can === true;
  if (!kind) return null;
  const creating = name === null && params.has("new");
  return (
    <section aria-label={kind.label} className="flex flex-col gap-3">
      {name === null && !creating ? <h2 className="text-sm font-medium">{kind.label}</h2> : null}
      {access.isPending ? <LoadingStatus>Loading</LoadingStatus> : null}
      {access.isError ? (
        <PlatformProblem error={access.error} retry={() => void access.refetch()} />
      ) : null}
      {access.data && !access.data.can ? <NoAccess permission={PERMISSION_AGENTS_READ} /> : null}
      {access.data?.can ? (
        name === null ? (
          creating && create.isPending ? (
            <LoadingStatus>Loading</LoadingStatus>
          ) : creating && mayCreate && kind.edit ? (
            <EditPage target={sharedTarget(kind)} version={{ form: kind.edit.empty, etag: null }} />
          ) : (
            <>
              {mayCreate ? (
                <Button asChild variant="outline" size="sm" className="self-start">
                  <Link href={`/admin/${slug}?new`} prefetch={false}>
                    New {kind.one}
                  </Link>
                </Button>
              ) : null}
              <SharedList kind={kind} />
            </>
          )
        ) : (
          <SharedDetail key={name} kind={kind} name={name} editing={params.has("edit")} />
        )
      ) : null}
    </section>
  );
}
