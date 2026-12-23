import type { AccessControlProvider } from "@refinedev/core";
import { readMe } from "@/lib/platform/access";
import { PERMISSION_AGENTS_READ } from "@/lib/platform/client";
import { SHARED_KINDS } from "./kinds";

/** The permission each screen needs, by Refine's resource and action. What is not listed is refused. */
const NEEDED: Readonly<Record<string, string>> = Object.fromEntries([
  ...["agents", ...SHARED_KINDS.map((k) => k.slug)].flatMap((resource) =>
    ["list", "show"].map((action) => [`${resource}/${action}`, PERMISSION_AGENTS_READ]),
  ),
  ["agents/edit", "platform:agents.write"],
  ["agents/create", "platform:agents.write"],
  // a write needs the kind's own permission, as the Platform API asks for it
  ...SHARED_KINDS.flatMap(({ slug, edit }) => (edit ? [[`${slug}/edit`, edit.permission]] : [])),
  ["secret-keys/list", "platform:secrets.pick"],
]);

/** What `GET /v1/me` lists, as Refine asks it. A hint for the screens: the Platform API checks every request. */
export const platformAccessProvider: AccessControlProvider = {
  can: async ({ resource, action }) => {
    const { permissions } = await readMe();
    const needed = NEEDED[`${resource}/${action}`];
    return { can: needed !== undefined && permissions.includes(needed) };
  },
};
