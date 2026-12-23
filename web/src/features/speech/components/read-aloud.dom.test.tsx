// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { fromMarkdown } from "mdast-util-from-markdown";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { resetSpeech, setSpeechEngine } from "../hooks/use-speech";
import { ReadAloud } from "./read-aloud";

/* The words of an answer are built on the press: a render of a long thread parses no answer. */

vi.mock("mdast-util-from-markdown", async (original) => {
  const real = await original<typeof import("mdast-util-from-markdown")>();
  return { ...real, fromMarkdown: vi.fn(real.fromMarkdown) };
});

const answer = (n: number) =>
  `## Step ${n}\n\n**Run** \`cargo test\`, see [the docs](https://example.com/).`;
const spoken: string[] = [];

beforeEach(() => {
  spoken.length = 0;
  vi.mocked(fromMarkdown).mockClear();
  setSpeechEngine({ speak: (words) => spoken.push(words), stop: () => {} });
});
afterEach(() => {
  cleanup();
  resetSpeech();
});

describe("Read aloud in a thread", () => {
  it("builds no words while the answers are drawn, and builds them once on a press", () => {
    const turns = Array.from({ length: 20 }, (_, n) => ({ id: `run:${n}`, text: answer(n) }));
    render(
      <TooltipProvider>
        {turns.map((turn) => (
          <ReadAloud key={turn.id} id={turn.id} text={turn.text} />
        ))}
      </TooltipProvider>,
    );
    const buttons = screen.getAllByRole("button", { name: "Read aloud" });
    expect(buttons).toHaveLength(20);
    expect(fromMarkdown).not.toHaveBeenCalled();

    fireEvent.click(buttons[3] as HTMLElement);
    expect(fromMarkdown).toHaveBeenCalledTimes(1);
    expect(spoken).toEqual(["Step 3\nRun cargo test, see the docs."]);

    // the press that stops it builds nothing
    fireEvent.click(buttons[3] as HTMLElement);
    expect(fromMarkdown).toHaveBeenCalledTimes(1);
  });
});
