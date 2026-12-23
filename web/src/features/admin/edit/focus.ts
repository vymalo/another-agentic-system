import { useEffect, useRef } from "react";

/**
 * After a row is removed its button is gone and the focus would fall to the page: it goes to the button that removes
 * the next row, or to the one that adds when there is no next row. The container holds `[data-remove]` and `[data-add]`.
 */
export function useFocusAfterRemove() {
  const container = useRef<HTMLDivElement>(null);
  const removedAt = useRef<number | null>(null);
  useEffect(() => {
    const at = removedAt.current;
    if (at === null) return;
    removedAt.current = null;
    const next = container.current?.querySelectorAll<HTMLElement>("[data-remove]")[at];
    (next ?? container.current?.querySelector<HTMLElement>("[data-add]"))?.focus();
  });
  const removed = (index: number) => {
    removedAt.current = index;
  };
  return [container, removed] as const;
}
