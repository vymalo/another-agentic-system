"use client";

import {
  DownloadIcon,
  FileArchiveIcon,
  FileCodeIcon,
  FileIcon,
  FileJsonIcon,
  FileSpreadsheetIcon,
  FileTextIcon,
  ImageIcon,
  ImageOffIcon,
  RotateCcwIcon,
} from "lucide-react";
import { useEffect, useState } from "react";
import { Hint } from "@/components/hint";
import { useObjectUrl } from "@/features/chat/hooks/use-object-url";
import { fetchFileBlob, fileRefOf, framesOfFile, saveBlob } from "@/features/chat/lib/file-access";
import { binaryPreviewKindOf } from "@/features/chat/lib/file-preview";
import {
  fileAlt,
  fileKindOf,
  fileTitle,
  formatSize,
  type KeptFile,
  readTextPreview,
  TEXT_PREVIEW_BYTES,
  type TextPreview,
} from "@/features/chat/lib/files";
import { cn } from "@/lib/utils";
import { BinaryPreview, type PreviewLimits } from "./binary-preview";

/*
 * A file the agent made and the artifact store kept (ADR 0032): its name, its size, a download, and
 * a preview when the type has one. Everything about the file is the agent's text and drawn as text.
 * The bytes are read through the file's `href` and from nothing else (ADR 0133: a file is a procedure of
 * the API, so no link can carry it): an image is an `<img src>` of an object URL (never inline markup,
 * so an SVG runs nothing and loads nothing), a text file is read (the first 64 KiB) and drawn in a
 * `<pre>`, a PDF or an xlsx/ods sheet is drawn by the web itself (`binary-preview.tsx`), any other type is the card alone, and the download is a read that is saved
 * (`lib/file-access.ts`).
 */

/**
 * A picture of the file; if the browser cannot decode it, the card says so and keeps the download.
 * `inline` is a picture in the agent's words: it sits in a paragraph, so its lines are spans, and
 * the file has no card of its own to download from.
 */
export function FileImage({
  file,
  alt,
  className,
  inline = false,
}: {
  file: KeptFile;
  /** What the picture says in words; the file's name when the agent gave no better. */
  alt?: string | undefined;
  className?: string;
  inline?: boolean;
}) {
  const [broken, setBroken] = useState(false);
  const object = useObjectUrl(file.href, true);
  const Line = inline ? "span" : "p";
  if (broken || object.state === "error") {
    return (
      <Line
        data-slot="file-image-error"
        className="flex items-center gap-2 rounded-md border border-dashed px-2.5 py-2 text-xs text-muted-foreground"
      >
        <ImageOffIcon aria-hidden="true" className="size-4 shrink-0" />
        <span>
          {inline
            ? "The image could not be shown."
            : "The image could not be shown. You can still download it."}
        </span>
      </Line>
    );
  }
  if (object.state !== "ready") {
    return (
      <Line data-slot="file-image-loading" className="block text-xs text-muted-foreground">
        Loading the image…
      </Line>
    );
  }
  return (
    // biome-ignore lint/performance/noImgElement: a same-origin file the API serves; next/image would proxy it
    <img
      data-slot="file-image"
      src={object.url}
      alt={alt ?? fileAlt(file)}
      loading="lazy"
      decoding="async"
      referrerPolicy="no-referrer"
      onError={() => setBroken(true)}
      className={className ?? "max-h-96 max-w-full rounded-lg border bg-muted/30 object-contain"}
    />
  );
}

type Loaded = { state: "loading" } | { state: "error" } | ({ state: "ready" } & TextPreview);

/** The first bytes of a text file, as text in a scrollable box. */
function FileText({ file }: { file: KeptFile }) {
  const [loaded, setLoaded] = useState<Loaded>({ state: "loading" });
  useEffect(() => {
    const controller = new AbortController();
    setLoaded({ state: "loading" });
    const ref = fileRefOf(file.href);
    if (!ref) {
      setLoaded({ state: "error" });
      return;
    }
    readTextPreview(framesOfFile(ref, false, controller.signal), fetch, controller.signal).then(
      (preview) => setLoaded({ state: "ready", ...preview }),
      () => {
        if (!controller.signal.aborted) setLoaded({ state: "error" });
      },
    );
    return () => controller.abort();
  }, [file.href]);

  if (loaded.state === "loading") {
    return <p className="text-xs text-muted-foreground">Loading the preview…</p>;
  }
  if (loaded.state === "error") {
    return (
      <p className="text-xs text-muted-foreground" data-slot="file-text-error">
        The preview could not be loaded. You can still download the file.
      </p>
    );
  }
  return (
    <>
      <pre
        data-slot="file-text"
        // biome-ignore lint/a11y/noNoninteractiveTabindex: a scrollable region must be reachable by keyboard
        tabIndex={0}
        className="max-h-96 overflow-auto rounded-lg bg-muted/60 p-3 font-mono text-xs leading-relaxed whitespace-pre-wrap [overflow-wrap:anywhere]"
      >
        {loaded.text}
      </pre>
      {loaded.truncated ? (
        <p className="text-xs text-muted-foreground" data-slot="file-text-truncated">
          Showing the first {TEXT_PREVIEW_BYTES / 1024} KiB of {formatSize(file.size)}. Download the
          file to read all of it.
        </p>
      ) : null}
    </>
  );
}

const DOWNLOAD_CLASS =
  "inline-flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-full border text-foreground no-underline transition-colors hover:bg-muted focus-visible:outline-offset-2";

/**
 * The download, an icon (its name, "Download results.png", is its `aria-label` and its tooltip): a button that
 * reads the file through the API and saves it (ADR 0133).
 */
export function DownloadControl({ file, title }: { file: KeptFile; title: string }) {
  const [failed, setFailed] = useState(false);
  // a download that failed is a retry, in another shape as well as in red
  const icon = failed ? (
    <RotateCcwIcon aria-hidden="true" className="size-3.5" />
  ) : (
    <DownloadIcon aria-hidden="true" className="size-3.5" />
  );
  return (
    <Hint label={failed ? "Download failed, try again" : "Download"}>
      <button
        type="button"
        data-slot="file-download"
        aria-label={failed ? `Download ${title} (it failed, try again)` : `Download ${title}`}
        onClick={() => {
          setFailed(false);
          fetchFileBlob(file.href, { download: true }).then(
            (blob) => saveBlob(blob, title),
            () => setFailed(true),
          );
        }}
        className={cn(DOWNLOAD_CLASS, failed && "border-destructive text-destructive")}
      >
        {icon}
      </button>
    </Hint>
  );
}

/** The icon of a card says what kind of file it is; its size and type stay as words beside it. */
const ICON = {
  image: ImageIcon,
  json: FileJsonIcon,
  table: FileSpreadsheetIcon,
  code: FileCodeIcon,
  archive: FileArchiveIcon,
  text: FileTextIcon,
  file: FileIcon,
} as const;

/** The card of a kept file, in the turn after the agent's words. */
export function KeptFileCard({
  file,
  previewLimits,
}: {
  file: KeptFile;
  /** How much of a PDF or a sheet is drawn (tests set it; the defaults are in `lib/file-preview.ts`). */
  previewLimits?: PreviewLimits;
}) {
  const title = fileTitle(file);
  const kind = fileKindOf(file);
  const Icon = ICON[kind];
  const binary = binaryPreviewKindOf(file);
  const details = [formatSize(file.size), file.mimeType].filter(Boolean).join(" · ");
  return (
    <div
      data-slot="file-card"
      data-preview={file.preview ?? "none"}
      data-file-kind={kind}
      className="flex w-full max-w-xl min-w-0 flex-col gap-2 rounded-xl border bg-card p-3.5 sm:p-4"
    >
      <div className="flex min-w-0 items-center gap-3">
        <span
          aria-hidden="true"
          className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-muted text-muted-foreground"
        >
          <Icon className="size-4.5" />
        </span>
        <div className="min-w-0 flex-1">
          <p data-slot="file-name" className="text-sm font-medium [overflow-wrap:anywhere]">
            {title}
          </p>
          {details ? (
            <p data-slot="file-details" className="truncate text-xs text-muted-foreground">
              {details}
            </p>
          ) : null}
        </div>
        <DownloadControl file={file} title={title} />
      </div>
      {file.preview === "image" ? <FileImage file={file} /> : null}
      {file.preview === "text" ? <FileText file={file} /> : null}
      {binary ? <BinaryPreview file={file} kind={binary} limits={previewLimits} /> : null}
    </div>
  );
}
