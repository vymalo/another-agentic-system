import { useCan, useList } from "@refinedev/core";
import type { PlatformError } from "@/lib/platform/client";
import type { SharedObject } from "@/lib/platform/types";
import { type Catalog, type Catalogs, PICK_RESOURCES } from "../lib/shared-picks";

/** One kind's list. A value is never dropped for what could not be read: the box then only shows it. */
function useCatalog(resource: string): Catalog {
  const access = useCan({ resource, action: "list" });
  const may = access.data?.can;
  const { query, result } = useList<SharedObject & { id: string }, PlatformError>({
    resource,
    pagination: { mode: "off" },
    errorNotification: false,
    queryOptions: { enabled: may === true },
  });
  const state =
    may === false ? "forbidden" : query.isError ? "failed" : query.isSuccess ? "ready" : "loading";
  return {
    state,
    objects: state === "ready" ? result.data : [],
    retry: () => void query.refetch(),
  };
}

/** The lists the four boxes of an agent form choose from. */
export function useSharedPicks(): Catalogs {
  return {
    environment: useCatalog(PICK_RESOURCES.environment),
    securityProfile: useCatalog(PICK_RESOURCES.securityProfile),
    toolUniverse: useCatalog(PICK_RESOURCES.toolUniverse),
    policy: useCatalog(PICK_RESOURCES.policy),
  };
}
