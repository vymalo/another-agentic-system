import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { beforeAll, describe, expect, it } from "vitest";
import {
  BINARY_PREVIEW_MAX_BYTES,
  binaryPreviewKindOf,
  openPdfPreview,
  readFileBytes,
  readSheetPreview,
} from "@/features/chat/lib/file-preview";
import { fileFrames, redirectedFile } from "@/features/chat/lib/file-testing";

// vitest resolves the worker from the package, as the browser build does with `new URL(..., import.meta.url)`
beforeAll(async () => {
  const pdfjs = await import("pdfjs-dist/legacy/build/pdf.mjs");
  pdfjs.GlobalWorkerOptions.workerSrc = pathToFileURL(
    createRequire(import.meta.url).resolve("pdfjs-dist/legacy/build/pdf.worker.min.mjs"),
  ).href;
});

const fixture = (name: string) =>
  new Uint8Array(readFileSync(path.resolve("src/test/fixtures", name)));

const base = { sha256: "a".repeat(64), href: "/h", name: "f", preview: null, size: 1024 };

describe("binaryPreviewKindOf", () => {
  it("names a PDF and a spreadsheet by the sniffed type, else by the extension", () => {
    expect(binaryPreviewKindOf({ ...base, mimeType: "application/pdf" })).toBe("pdf");
    expect(binaryPreviewKindOf({ ...base, filename: "Report.PDF" })).toBe("pdf");
    expect(
      binaryPreviewKindOf({
        ...base,
        mimeType: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
      }),
    ).toBe("sheet");
    expect(binaryPreviewKindOf({ ...base, filename: "stock.ods" })).toBe("sheet");
  });

  it("leaves CSV, text, images and unknown types to what they have today", () => {
    expect(binaryPreviewKindOf({ ...base, mimeType: "text/csv", preview: "text" })).toBeUndefined();
    expect(binaryPreviewKindOf({ ...base, filename: "a.csv" })).toBeUndefined();
    expect(binaryPreviewKindOf({ ...base, filename: "a.bin" })).toBeUndefined();
  });

  it("keeps today's behaviour for a file over the size limit", () => {
    const big = { ...base, mimeType: "application/pdf", size: BINARY_PREVIEW_MAX_BYTES + 1 };
    expect(binaryPreviewKindOf(big)).toBeUndefined();
    expect(binaryPreviewKindOf({ ...big, size: BINARY_PREVIEW_MAX_BYTES })).toBe("pdf");
  });
});

describe("readFileBytes", () => {
  it("joins the frames of a file", async () => {
    const bytes = await readFileBytes(fileFrames(fixture("two-pages.pdf"), { piece: 100 }));
    expect(bytes).toEqual(fixture("two-pages.pdf"));
  });

  it("refuses a file longer than the limit without reading the rest", async () => {
    await expect(
      readFileBytes(fileFrames(new Uint8Array(500), { piece: 100 }), fetch, undefined, 250),
    ).rejects.toThrow(/too large/);
  });

  it("reads a redirect from the bucket, without credentials", async () => {
    const calls: Array<[string, RequestInit | undefined]> = [];
    const fetcher = (async (url: string, init?: RequestInit) => {
      calls.push([url, init]);
      return new Response(fixture("two-pages.pdf"));
    }) as unknown as typeof fetch;
    const bytes = await readFileBytes(redirectedFile("https://bucket.test/f"), fetcher);
    expect(bytes).toEqual(fixture("two-pages.pdf"));
    expect(calls[0]?.[1]?.credentials).toBe("omit");
  });
});

describe("readSheetPreview", () => {
  it("returns the first rows of the first sheet and how many there are", async () => {
    const sheet = await readSheetPreview(fixture("stock.xlsx"), { maxRows: 3 });
    expect(sheet.sheetName).toBe("Stock");
    expect(sheet.totalRows).toBe(8);
    expect(sheet.rows).toEqual([
      ["name", "qty", "total"],
      ["item 1", "1", "2"],
      ["item 2", "2", "4"],
    ]);
  });

  it("shows every row of a short sheet", async () => {
    const sheet = await readSheetPreview(fixture("stock.xlsx"));
    expect(sheet.rows).toHaveLength(8);
  });

  it("reads an ODS file the same way", async () => {
    const sheet = await readSheetPreview(fixture("stock.ods"), { maxRows: 2 });
    expect(sheet.rows[1]).toEqual(["item 1", "1", "2"]);
  });

  it("shows the stored value of a formula and never evaluates it", async () => {
    // the file says B2*2 = 2 for the first row, but a cached value of 99 is what it holds
    const XLSX = await import("xlsx");
    const ws = XLSX.utils.aoa_to_sheet([["x"]]);
    ws.A2 = { t: "n", f: "1+1", v: 99 };
    ws["!ref"] = "A1:A2";
    const wb = XLSX.utils.book_new();
    XLSX.utils.book_append_sheet(wb, ws, "S");
    const bytes = new Uint8Array(XLSX.write(wb, { type: "array", bookType: "xlsx" }));
    expect((await readSheetPreview(bytes)).rows[1]).toEqual(["99"]);
  });

  it("cuts the columns too", async () => {
    const sheet = await readSheetPreview(fixture("stock.xlsx"), { maxColumns: 2 });
    expect(sheet.rows[0]).toEqual(["name", "qty"]);
    expect(sheet.totalColumns).toBe(3);
  });

  it("throws on bytes that are no spreadsheet", async () => {
    await expect(readSheetPreview(new TextEncoder().encode("\u0000\u0001 nope"))).rejects.toThrow();
  });
});

describe("openPdfPreview", () => {
  it("counts the pages and offers the first ones", async () => {
    const pdf = await openPdfPreview(fixture("two-pages.pdf"), { maxPages: 1 });
    expect(pdf.pageCount).toBe(2);
    expect(pdf.shownPages).toBe(1);
    await pdf.destroy();
  });

  it("shows every page of a short file", async () => {
    const pdf = await openPdfPreview(fixture("two-pages.pdf"));
    expect(pdf.shownPages).toBe(2);
    await pdf.destroy();
  });

  it("throws on bytes that are no PDF", async () => {
    await expect(openPdfPreview(new TextEncoder().encode("not a pdf"))).rejects.toThrow();
  });
});
