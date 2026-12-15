import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { closeWhenHidden, HIDDEN_CLOSE_MS } from "./hidden-close";

/** A document that is only its visibility and the listeners of it. */
function fakeDoc(initial: "visible" | "hidden" = "visible") {
  const listeners = new Set<() => void>();
  const doc = {
    visibilityState: initial as DocumentVisibilityState,
    addEventListener: (_: string, l: () => void) => void listeners.add(l),
    removeEventListener: (_: string, l: () => void) => void listeners.delete(l),
  };
  return {
    doc,
    set(state: DocumentVisibilityState) {
      doc.visibilityState = state;
      for (const l of [...listeners]) l();
    },
    listeners,
  };
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe("the stream is closed when the page is hidden (docs/api/notifications-v1.md, Presence)", () => {
  it("closes after 30 seconds hidden, and not before", () => {
    const { doc, set } = fakeDoc();
    const close = vi.fn();
    closeWhenHidden({ close, open: vi.fn(), doc });
    set("hidden");
    vi.advanceTimersByTime(HIDDEN_CLOSE_MS - 1);
    expect(close).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(close).toHaveBeenCalledTimes(1);
  });

  it("keeps the stream of a page that comes back in time", () => {
    const { doc, set } = fakeDoc();
    const close = vi.fn();
    const open = vi.fn();
    closeWhenHidden({ close, open, doc });
    set("hidden");
    vi.advanceTimersByTime(HIDDEN_CLOSE_MS - 1000);
    set("visible");
    vi.advanceTimersByTime(HIDDEN_CLOSE_MS * 2);
    expect(close).not.toHaveBeenCalled();
    expect(open).not.toHaveBeenCalled();
  });

  it("opens again on return, once, only for a stream it closed", () => {
    const { doc, set } = fakeDoc();
    const close = vi.fn();
    const open = vi.fn();
    closeWhenHidden({ close, open, doc });
    set("hidden");
    vi.advanceTimersByTime(HIDDEN_CLOSE_MS);
    set("visible");
    set("visible");
    expect(open).toHaveBeenCalledTimes(1);
    set("hidden");
    vi.advanceTimersByTime(HIDDEN_CLOSE_MS);
    expect(close).toHaveBeenCalledTimes(2);
  });

  it("counts a page that is hidden when it starts watching", () => {
    const { doc } = fakeDoc("hidden");
    const close = vi.fn();
    closeWhenHidden({ close, open: vi.fn(), doc });
    vi.advanceTimersByTime(HIDDEN_CLOSE_MS);
    expect(close).toHaveBeenCalledTimes(1);
  });

  it("stops watching: no listener and no timer is left", () => {
    const { doc, set, listeners } = fakeDoc();
    const close = vi.fn();
    const stop = closeWhenHidden({ close, open: vi.fn(), doc });
    set("hidden");
    stop();
    vi.advanceTimersByTime(HIDDEN_CLOSE_MS * 2);
    expect(close).not.toHaveBeenCalled();
    expect(listeners.size).toBe(0);
  });
});
