import type { AccessControlProvider } from "@refinedev/core";
import { readMe } from "@/lib/platform/access";
import { PERMISSION_AGENTS_READ } from "@/lib/platform/client";

/** The permission each screen needs, by Refine's resource and action. What is not listed is refused. */
const NEEDED: Readonly<Record<string, string>> = {
  "agents/list": PERMISSION_AGENTS_READ,
  "agents/show": PERMISSION_AGENTS_READ,
};

/** What `GET /v1/me` lists, as Refine asks it. A hint for the screens: the Platform API checks every request. */
export const platformAccessProvider: AccessControlProvider = {
  can: async ({ resource, action }) => {
    const { permissions } = await readMe();
    const needed = NEEDED[`${resource}/${action}`];
    return { can: needed !== undefined && permissions.includes(needed) };
  },
};
