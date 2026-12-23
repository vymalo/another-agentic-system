import type { SharedObject } from "@/lib/platform/types";
import { audienceWidening } from "../lib/audience";
import { platformDataProvider } from "../lib/data-provider";
import type { SharedKind } from "../lib/kinds";
import type { EditTarget } from "./edit-page";
import { undrawn } from "./form";

/** The edit screen of one object of a shared kind, or of a new one. */
export function sharedTarget(kind: SharedKind, name?: string): EditTarget {
  const list = `/admin/${kind.slug}`;
  const view = (object: string) => `${list}?name=${encodeURIComponent(object)}`;
  return {
    resource: kind.slug,
    one: kind.one,
    name,
    fields: () => kind.edit?.fields ?? [],
    undrawn,
    send: (draft) => draft,
    reread: async () => {
      const { data } = await platformDataProvider.getOne<SharedObject & { etag: string }>({
        resource: kind.slug,
        id: name as string,
      });
      const editable = data.managedBy === "dashboard" && !data.deleting;
      return editable && "form" in data.representation
        ? { form: data.representation.form, etag: data.etag }
        : null;
    },
    back: name === undefined ? list : view(name),
    view,
    intro: kind.edit?.intro,
    // a new object is named by no agent yet
    more:
      name !== undefined && kind.edit?.fields.some((f) => f.key === "audience")
        ? audienceWidening
        : undefined,
  };
}
