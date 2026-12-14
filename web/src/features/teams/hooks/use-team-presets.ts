import { useEffect, useState } from "react";
import { api } from "@/lib/api/client";
import type { ApiTeamSummary } from "@/lib/api/types";

/*
 * The presets a person may start a chat with (`listTeams`, docs/api/teams-v1.md): read once when a new chat opens, and only
 * when the deployment serves teams (`teams` of the configuration). Whatever goes wrong, the picker simply has no presets: a
 * chat without a team is always possible, and the page "My teams" says what is wrong.
 */
export function useTeamPresets(offered: boolean): readonly ApiTeamSummary[] {
  const [items, setItems] = useState<readonly ApiTeamSummary[]>([]);
  useEffect(() => {
    if (!offered) {
      setItems([]);
      return;
    }
    let alive = true;
    api
      .listTeams({})
      .then(({ data }) => {
        if (alive) setItems(data?.items ?? []);
      })
      .catch(() => {
        if (alive) setItems([]);
      });
    return () => {
      alive = false;
    };
  }, [offered]);
  return items;
}
