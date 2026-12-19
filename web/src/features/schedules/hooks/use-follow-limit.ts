import { useEffect, useState } from "react";
import { api } from "@/lib/api/client";

/*
 * How long this app may go without seeing the person signed in before a schedule that follows their roles is held
 * (`auth.followRoles.maxAgeHours`). The schedules API serves no such value; `listMyApiKeys` does, so it is read once
 * from there. A read that fails, or a deployment that serves none, leaves it undefined: the note then names no number.
 */
export function useFollowLimit(): number | undefined {
  const [hours, setHours] = useState<number | undefined>(undefined);
  useEffect(() => {
    let alive = true;
    api
      .listMyApiKeys({})
      .then(({ data }) => {
        if (alive && typeof data?.followRolesMaxAgeHours === "number") {
          setHours(data.followRolesMaxAgeHours);
        }
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);
  return hours;
}
