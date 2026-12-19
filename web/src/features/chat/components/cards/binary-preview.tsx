"use client";

import { useEffect, useRef, useState } from "react";
import { fileRefOf, framesOfFile } from "@/features/chat/lib/file-access";
import { openPdfPreview, type PdfPreview, readFileBytes } from "@/features/chat/lib/file-preview";
import { fileTitle, type KeptFile } from "@/features/chat/lib/files";

/*
 * The first pages of a PDF, drawn from the bytes the card reads through the file's
 * `href` (`lib/file-preview.ts`). The parsers load on demand. A page is a canvas.
 */

export type PreviewLimits = { maxPages?: number };

const NOTE = "text-xs text-muted-foreground";
const PAGE_WIDTH = 560;

function useFileBytes(file: KeptFile) {
  const [state, setState] = useState<
    { state: "loading" } | { state: "error" } | { state: "ready"; bytes: Uint8Array }
  >({ state: "loading" });
  useEffect(() => {
    const controller = new AbortController();
    setState({ state: "loading" });
    const ref = fileRefOf(file.href);
    if (!ref) {
      setState({ state: "error" });
      return;
    }
    readFileBytes(framesOfFile(ref, false, controller.signal), fetch, controller.signal).then(
      (bytes) => {
        if (!controller.signal.aborted) setState({ state: "ready", bytes });
      },
      () => {
        if (!controller.signal.aborted) setState({ state: "error" });
      },
    );
    return () => controller.abort();
  }, [file.href]);
  return state;
}

function PreviewError() {
  return (
    <p className={NOTE} data-slot="file-preview-error">
      The preview could not be loaded. You can still download the file.
    </p>
  );
}

function Truncated({ shown, total, unit }: { shown: number; total: number; unit: string }) {
  if (shown >= total) return null;
  return (
    <p className={NOTE} data-slot="file-preview-truncated">
      Showing the first {shown} of {total} {unit}. Download the file to see all of it.
    </p>
  );
}

function PdfPages({
  file,
  bytes,
  maxPages,
}: {
  file: KeptFile;
  bytes: Uint8Array;
  maxPages?: number;
}) {
  const [pdf, setPdf] = useState<PdfPreview | "error" | null>(null);
  const canvases = useRef<Array<HTMLCanvasElement | null>>([]);
  useEffect(() => {
    let opened: PdfPreview | undefined;
    let gone = false;
    openPdfPreview(bytes, maxPages === undefined ? {} : { maxPages }).then(
      (p) => {
        if (gone) void p.destroy();
        else {
          opened = p;
          setPdf(p);
        }
      },
      () => {
        if (!gone) setPdf("error");
      },
    );
    return () => {
      gone = true;
      void opened?.destroy();
    };
  }, [bytes, maxPages]);
  useEffect(() => {
    if (!pdf || pdf === "error") return;
    let cancelled = false;
    (async () => {
      for (let n = 1; n <= pdf.shownPages && !cancelled; n++) {
        const canvas = canvases.current[n - 1];
        if (canvas) await pdf.renderPage(n, canvas, PAGE_WIDTH).catch(() => undefined);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [pdf]);

  if (pdf === "error") return <PreviewError />;
  if (!pdf) return <p className={NOTE}>Loading the preview…</p>;
  const title = fileTitle(file);
  return (
    <div data-slot="file-preview" data-preview-kind="pdf" className="flex flex-col gap-2">
      <div className="flex max-h-[32rem] flex-col items-center gap-3 overflow-auto rounded-lg bg-muted/60 p-3">
        {Array.from({ length: pdf.shownPages }, (_, i) => (
          <canvas
            // biome-ignore lint/suspicious/noArrayIndexKey: the pages are a fixed run of numbers
            key={i}
            ref={(el) => {
              canvases.current[i] = el;
            }}
            role="img"
            aria-label={`Page ${i + 1} of ${pdf.pageCount} of ${title}`}
            className="max-w-full rounded border bg-white"
          />
        ))}
      </div>
      <Truncated shown={pdf.shownPages} total={pdf.pageCount} unit="pages" />
    </div>
  );
}

/** The preview of a PDF inside a file card. */
export function BinaryPreview({ file, limits = {} }: { file: KeptFile; limits?: PreviewLimits }) {
  const loaded = useFileBytes(file);
  if (loaded.state === "loading") return <p className={NOTE}>Loading the preview…</p>;
  if (loaded.state === "error") return <PreviewError />;
  return <PdfPages file={file} bytes={loaded.bytes} maxPages={limits.maxPages} />;
}
