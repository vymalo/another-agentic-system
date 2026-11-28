"use client";

import { useThreadView } from "@/features/chat/components/thread-view";

/**
 * The suggestions under a job's final answer (ADR 0035, amended 2026-11-28). A chip puts its text
 * in the message box and focuses it: it **never sends** and starts no run (ADR 0013, rule 7). The
 * text is the orchestrator's model's, bounded by the contract and drawn as text.
 */
export function SuggestionChips({ suggestions }: { suggestions: readonly string[] }) {
  const { fillComposer } = useThreadView();
  // no box to fill (a thread the person may only read): the suggestions are not offered
  if (!fillComposer || suggestions.length === 0) return null;
  return (
    <ul data-slot="suggestion-chips" aria-label="Suggestions" className="flex flex-wrap gap-2">
      {suggestions.map((text) => (
        <li key={text}>
          <button
            type="button"
            onClick={() => fillComposer?.(text)}
            className="h-9 cursor-pointer rounded-full border bg-background px-3.5 text-[0.8125rem] text-foreground/85 transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2"
          >
            {text}
          </button>
        </li>
      ))}
    </ul>
  );
}
