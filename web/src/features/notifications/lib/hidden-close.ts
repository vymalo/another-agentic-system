/**
 * The connect stream is closed when the page has been hidden for 30 seconds, and opened again on return
 * (docs/api/notifications-v1.md, "Presence"): while it is open the device gets no push for the thread, so a hidden tab
 * must not hold it. Opening again resumes from the last event the page read, so nothing is lost.
 */
export const HIDDEN_CLOSE_MS = 30_000;

type Doc = {
  readonly visibilityState: DocumentVisibilityState;
  addEventListener(type: "visibilitychange", listener: () => void): void;
  removeEventListener(type: "visibilitychange", listener: () => void): void;
};

export type HiddenCloseOptions = {
  /** Close the stream. */
  close: () => void;
  /** Open it again. */
  open: () => void;
  after?: number;
  doc?: Doc;
};

/** Watches the page's visibility; returns what stops the watching. A stream this closed is the one it opens. */
export function closeWhenHidden({
  close,
  open,
  after = HIDDEN_CLOSE_MS,
  doc = document,
}: HiddenCloseOptions): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let closed = false;
  const settle = () => {
    if (doc.visibilityState === "hidden") {
      if (timer !== undefined || closed) return;
      timer = setTimeout(() => {
        timer = undefined;
        closed = true;
        close();
      }, after);
      return;
    }
    clearTimeout(timer);
    timer = undefined;
    if (closed) {
      closed = false;
      open();
    }
  };
  doc.addEventListener("visibilitychange", settle);
  settle();
  return () => {
    doc.removeEventListener("visibilitychange", settle);
    clearTimeout(timer);
  };
}
