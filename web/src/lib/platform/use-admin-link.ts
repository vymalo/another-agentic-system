import { useEffect, useState } from "react";
import { runtimeReady } from "@/lib/runtime-config";

/**
 * Whether the account menu links to `/admin`: the deployment configures a Platform API and it says the person may
 * read agents. With no `platformApiUrl` the client is not even loaded and nothing is asked. A failed read is no link:
 * the page, opened by its address, says why.
 */
export function useAdminLink(): boolean {
  const [shown, setShown] = useState(false);
  useEffect(() => {
    let live = true;
    void runtimeReady().then(async ({ platformApiUrl }) => {
      if (!platformApiUrl) return;
      try {
        const [{ readMe }, { PERMISSION_AGENTS_READ }] = await Promise.all([
          import("./access"),
          import("./client"),
        ]);
        const me = await readMe();
        if (live) setShown(me.permissions.includes(PERMISSION_AGENTS_READ));
      } catch {
        // no link
      }
    });
    return () => {
      live = false;
    };
  }, []);
  return shown;
}
