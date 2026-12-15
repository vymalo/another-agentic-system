"use client";

import { useEffect, useState } from "react";
import { clock, secondsLeft } from "../lib/cards";

/**
 * "Goes on by itself in 29 min": the seconds a timer of the orchestrator has left, counted from the instant the card says.
 * It is words only: the orchestrator's timer decides and the card changes when the stream says so, so a clock that has run
 * out says "any moment" and waits. It ticks once a second, is not a live region (a screen reader would be read to every
 * second) and stops when the card is answered, because the card then stops drawing it.
 */
export function Countdown({
  startedAt,
  afterSeconds,
  lead,
  done,
}: {
  startedAt: string | undefined;
  afterSeconds: number | undefined;
  /** The words before the time: "Goes on by itself", "Expires". */
  lead: string;
  /** The words when the time is up. */
  done: string;
}) {
  const [now, setNow] = useState(() => Date.now());
  const left = secondsLeft(startedAt, afterSeconds, now);
  const running = left !== undefined && left > 0;
  useEffect(() => {
    if (!running) return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [running]);
  if (left === undefined) return null;
  return (
    <span data-slot="countdown" className="tabular-nums">
      {left === 0 ? done : `${lead} in ${clock(left)}`}
    </span>
  );
}
