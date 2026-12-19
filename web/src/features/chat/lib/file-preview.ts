import type { KeptFile } from "@/features/chat/lib/files";
import type { FileFrame } from "@/lib/api/rpc";

/*
 * The preview of a PDF and of a spreadsheet, drawn by the web from the bytes it reads through the file's `href` (ADR 0133)
 * and from nothing else: the API has no preview kind for them (`preview` stays `null`), so this adds no route, field or
 * media type. Both parsers are loaded on demand, so the main bundle does not carry them. Nothing in the file runs:
 * a PDF has no scripting, no eval and no annotation layer, and a spreadsheet's formulas are never evaluated (the
 * value the file stored is shown). A file over `BINARY_PREVIEW_MAX_BYTES` is not read, and keeps the card alone.
 */

/** The longest file read whole for a preview: neither format can be read from its first bytes alone. */
export const BINARY_PREVIEW_MAX_BYTES = 10 * 1024 * 1024;
/** How many pages of a PDF are drawn. */
export const PDF_PREVIEW_PAGES = 3;
/** How many rows and columns of a sheet are shown. */
export const SHEET_PREVIEW_ROWS = 20;
export const SHEET_PREVIEW_COLUMNS = 12;

export type BinaryPreviewKind = "pdf" | "sheet";

const SHEET_MIME =
  /^application\/(vnd\.openxmlformats-officedocument\.spreadsheetml\.sheet|vnd\.oasis\.opendocument\.spreadsheet)$/;

/**
 * Whether a file has a client-side preview, and which: a PDF or an xlsx/ods sheet (by the type the worker sniffed, else
 * by the extension) that the API gave no preview of and that is not over the size limit. CSV and text keep their own.
 */
export function binaryPreviewKindOf(
  file: Pick<KeptFile, "mimeType" | "preview" | "name" | "size"> & {
    filename?: string | undefined;
  },
): BinaryPreviewKind | undefined {
  if (file.preview !== null || file.size > BINARY_PREVIEW_MAX_BYTES) return undefined;
  const type = file.mimeType?.split(";")[0]?.trim().toLowerCase() ?? "";
  if (type === "application/pdf") return "pdf";
  if (SHEET_MIME.test(type)) return "sheet";
  const extension = (file.filename ?? file.name).toLowerCase().match(/\.([a-z0-9]+)$/)?.[1];
  if (extension === "pdf") return "pdf";
  if (extension === "xlsx" || extension === "ods") return "sheet";
  return undefined;
}

/**
 * The whole file, from the frames the API answers with (`framesOfFile`) or from the bucket when it sends a `redirect`.
 * Throws when the API refuses it, or when it is longer than `max` (the rest is not read).
 */
export async function readFileBytes(
  frames: AsyncIterable<FileFrame>,
  fetcher: typeof fetch = fetch,
  signal?: AbortSignal,
  max: number = BINARY_PREVIEW_MAX_BYTES,
): Promise<Uint8Array> {
  const chunks: Uint8Array[] = [];
  let read = 0;
  const take = (value: Uint8Array) => {
    read += value.length;
    if (read > max) throw new Error("the file is too large to preview");
    chunks.push(value);
  };
  for await (const frame of frames) {
    if (frame.kind === "redirect") {
      if (!frame.location) throw new Error("the file could not be read (a redirect to nowhere)");
      const res = await fetcher(frame.location, {
        credentials: "omit",
        referrerPolicy: "no-referrer",
        ...(signal ? { signal } : {}),
      });
      if (!res.ok) throw new Error(`the file could not be read (${res.status})`);
      const bytes = new Uint8Array(await res.arrayBuffer());
      take(bytes);
      return bytes;
    }
    if (frame.kind !== "data" || frame.data == null) continue;
    take(frame.data instanceof Uint8Array ? frame.data : Uint8Array.from(frame.data));
  }
  const all = new Uint8Array(read);
  let at = 0;
  for (const chunk of chunks) {
    all.set(chunk, at);
    at += chunk.length;
  }
  return all;
}

export type SheetPreview = {
  sheetName: string;
  /** The cells as text, the first `maxRows` rows and `maxColumns` columns. */
  rows: string[][];
  totalRows: number;
  totalColumns: number;
};

/**
 * The first rows of the first sheet. SheetJS reads the file's stored values and never evaluates a formula; HTML and
 * formula text are not produced. Throws on bytes that are no spreadsheet.
 */
export async function readSheetPreview(
  bytes: Uint8Array,
  options: { maxRows?: number; maxColumns?: number } = {},
): Promise<SheetPreview> {
  const maxRows = options.maxRows ?? SHEET_PREVIEW_ROWS;
  const maxColumns = options.maxColumns ?? SHEET_PREVIEW_COLUMNS;
  // xlsx and ods are zip files; SheetJS would read anything else as CSV or HTML, which is not what the card promises
  if (bytes[0] !== 0x50 || bytes[1] !== 0x4b) throw new Error("the file is not a spreadsheet");
  const XLSX = await import("xlsx");
  const book = XLSX.read(bytes, {
    type: "array",
    cellFormula: false,
    cellHTML: false,
    cellStyles: false,
    bookVBA: false,
  });
  const sheetName = book.SheetNames[0];
  const sheet = sheetName === undefined ? undefined : book.Sheets[sheetName];
  if (sheetName === undefined || !sheet) throw new Error("the file holds no sheet");
  const ref = sheet["!ref"];
  const range = ref ? XLSX.utils.decode_range(ref) : undefined;
  const totalRows = range ? range.e.r - range.s.r + 1 : 0;
  const totalColumns = range ? range.e.c - range.s.c + 1 : 0;
  const all = XLSX.utils.sheet_to_json<unknown[]>(sheet, {
    header: 1,
    raw: false,
    defval: "",
    blankrows: true,
  });
  const rows = all
    .slice(0, maxRows)
    .map((row) => row.slice(0, maxColumns).map((cell) => (cell == null ? "" : String(cell))));
  return { sheetName, rows, totalRows, totalColumns };
}

export type PdfPreview = {
  pageCount: number;
  /** How many pages are offered: the first `maxPages`. */
  shownPages: number;
  /** Draws page `number` (from 1) on `canvas`, at most `width` CSS pixels wide. */
  renderPage(number: number, canvas: HTMLCanvasElement, width: number): Promise<void>;
  destroy(): Promise<void>;
};

/**
 * A PDF opened for drawing its first pages. The parser runs in a worker of the same origin; there is no scripting host, no eval path and XFA is
 * off, and no annotation or link layer is made. Throws on bytes that are no PDF.
 */
export async function openPdfPreview(
  bytes: Uint8Array,
  options: { maxPages?: number } = {},
): Promise<PdfPreview> {
  const maxPages = options.maxPages ?? PDF_PREVIEW_PAGES;
  const pdfjs = await import("pdfjs-dist/legacy/build/pdf.mjs");
  // a host (a test) may have set its own worker already
  if (!pdfjs.GlobalWorkerOptions.workerSrc) {
    pdfjs.GlobalWorkerOptions.workerSrc = new URL(
      "pdfjs-dist/legacy/build/pdf.worker.min.mjs",
      import.meta.url,
    ).toString();
  }
  const task = pdfjs.getDocument({
    // the parser may keep and transfer the buffer: hand it a copy
    data: bytes.slice(),
    enableXfa: false,
    stopAtErrors: false,
  });
  const doc = await task.promise;
  return {
    pageCount: doc.numPages,
    shownPages: Math.min(doc.numPages, maxPages),
    async renderPage(number, canvas, width) {
      const page = await doc.getPage(number);
      const base = page.getViewport({ scale: 1 });
      const scale = width / base.width;
      const viewport = page.getViewport({ scale });
      const ratio = globalThis.devicePixelRatio || 1;
      canvas.width = Math.floor(viewport.width * ratio);
      canvas.height = Math.floor(viewport.height * ratio);
      canvas.style.width = `${Math.floor(viewport.width)}px`;
      canvas.style.height = `${Math.floor(viewport.height)}px`;
      const context = canvas.getContext("2d");
      if (!context) return;
      await page.render({
        canvas,
        canvasContext: context,
        viewport,
        transform: ratio === 1 ? undefined : [ratio, 0, 0, ratio, 0, 0],
      }).promise;
    },
    destroy: () => task.destroy(),
  };
}
