"use client";

import { useMessagePartText } from "@assistant-ui/react";
import type { SyntaxHighlighterProps } from "@assistant-ui/react-markdown";
import { type FC, Fragment, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { highlightCode, languageFor, type Token, withinLimits } from "@/lib/highlight";

/*
 * The code of a fenced block in an answer. It is plain text first and always: the highlighter is a chunk loaded on
 * the first block, so the code is on the screen before any colour, and it stays plain for a language the web does
 * not bundle, for a block over the size limit (`withinLimits`) and when the highlighter fails.
 *
 * It is coloured only when the answer is final. A streaming answer rewrites the block many times a second, and
 * colouring each version would flicker (coloured, plain on the next piece, coloured again): so while the text part
 * is running the block is plain, and when it ends the block is coloured once and stays so.
 *
 * Colouring replaces the block's text nodes, and the browser drops a selection that was in them. The highlighter
 * loads late, after a person on a slow device may have begun to select the code (to copy or to quote it), so the
 * colours wait while the selection touches the block and are put in when it has left.
 */

type Highlighted = { code: string; language: string; lines: Token[][] };

/** Whether the person has something selected that reaches into `element`. */
function holdsSelection(element: Element | null): boolean {
  const selection = window.getSelection();
  if (!element || !selection || selection.isCollapsed) return false;
  return selection.getRangeAt(0).intersectsNode(element);
}

export const SyntaxHighlighter: FC<SyntaxHighlighterProps> = ({
  components: { Pre, Code },
  language,
  code,
}) => {
  const running = useMessagePartText().status.type === "running";
  const eligible = !running && languageFor(language) !== null && withinLimits(code);
  const [highlighted, setHighlighted] = useState<Highlighted | null>(null);
  const element = useRef<HTMLElement>(null);
  // the type of `Code` leaves `ref` out; React 19 gives it to a function component as a prop, and `Code` passes it on
  const elementRef = { ref: element } as object;

  useEffect(() => {
    if (!eligible) return;
    let current = true;
    let waiting: (() => void) | undefined;
    const stopWaiting = () => {
      if (waiting) document.removeEventListener("selectionchange", waiting);
      waiting = undefined;
    };
    highlightCode(code, language).then(
      (lines) => {
        if (!current || !lines) return;
        const colour = () => {
          if (holdsSelection(element.current)) return;
          stopWaiting();
          // at once: nothing can be selected between the look above and the new text nodes
          flushSync(() => setHighlighted({ code, language, lines }));
        };
        waiting = colour;
        document.addEventListener("selectionchange", colour);
        colour();
      },
      () => {
        // plain text stays: a highlighter that fails never fails the answer
      },
    );
    return () => {
      current = false;
      stopWaiting();
    };
  }, [eligible, code, language]);

  const lines =
    eligible && highlighted && highlighted.code === code && highlighted.language === language
      ? highlighted.lines
      : null;

  return (
    <Pre>
      <Code {...elementRef}>
        {lines
          ? lines.map((line, row) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: lines have no identity beyond their position
              <Fragment key={row}>
                {row > 0 ? "\n" : null}
                {line.map((token, column) => (
                  // biome-ignore lint/suspicious/noArrayIndexKey: tokens have no identity beyond their position
                  <span key={column} data-token="" style={token.style}>
                    {token.content}
                  </span>
                ))}
              </Fragment>
            ))
          : code}
        {lines && code.endsWith("\n") ? "\n" : null}
      </Code>
    </Pre>
  );
};
