import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

/**
 * Where the person is in the set: a bar of one segment a question, and the words for it (never the colour alone). `at` is
 * the question on screen; `at === total` is the review.
 */
export function QuestionProgress({ at, total }: { at: number; total: number }): ReactNode {
  const review = at === total;
  const words = review ? "Review your answers" : `Question ${at + 1} of ${total}`;
  return (
    <div data-slot="question-progress" className="flex items-center gap-3">
      <div
        role="progressbar"
        aria-label="Progress through the questions"
        aria-valuemin={0}
        aria-valuemax={total}
        aria-valuenow={at}
        aria-valuetext={words}
        className="flex flex-1 gap-1"
      >
        {Array.from({ length: total }, (_, i) => (
          <span
            // the questions are a fixed list; a segment has no identity but its place
            // biome-ignore lint/suspicious/noArrayIndexKey: as above
            key={i}
            className={cn(
              "h-1.5 flex-1 rounded-full",
              i < at || review ? "bg-brand" : i === at ? "bg-brand/50" : "bg-muted",
            )}
          />
        ))}
      </div>
      <p className="shrink-0 text-xs text-muted-foreground">{words}</p>
    </div>
  );
}
