// @vitest-environment jsdom

import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import type { KeptFile } from "@/features/chat/lib/files";

/*
 * A PDF and a spreadsheet are previewed by the web from the bytes of the file route (ADR 0133): the API names no preview
 * for them, so `preview` is `null` and the card draws the first pages or rows by itself.
 */
const files = vi.hoisted(() => ({ apiFiles: vi.fn(), publicFiles: vi.fn() }));
vi.mock("@/lib/api/client", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/lib/api/client")>()),
  apiFiles: files.apiFiles,
  publicFiles: files.publicFiles,
}));

import { fileFrames, refusedFile } from "@/features/chat/lib/file-testing";
import { KeptFileCard } from "./kept-file-card";

beforeAll(async () => {
  const pdfjs = await import("pdfjs-dist/legacy/build/pdf.mjs");
  pdfjs.GlobalWorkerOptions.workerSrc = pathToFileURL(
    createRequire(import.meta.url).resolve("pdfjs-dist/legacy/build/pdf.worker.min.mjs"),
  ).href;
});

const bytes = (name: string) =>
  new Uint8Array(readFileSync(path.resolve("src/test/fixtures", name)));
const SHA = "b".repeat(64);
const file = (over: Partial<KeptFile>): KeptFile => ({
  sha256: SHA,
  href: `/api/threads/t-1/artifacts/${SHA}`,
  size: 2048,
  name: "doc",
  preview: null,
  ...over,
});
const pdf = file({ filename: "report.pdf", mimeType: "application/pdf" });
const sheet = file({
  filename: "stock.xlsx",
  mimeType: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
});

beforeEach(() => {
  files.apiFiles.mockReset();
  files.publicFiles.mockReset();
  // jsdom has no canvas: the page is drawn nowhere, the card still names it
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("a PDF", () => {
  it("shows its pages as pictures named by their number, read through the session", async () => {
    files.apiFiles.mockImplementation(() => fileFrames(bytes("two-pages.pdf")));
    render(<KeptFileCard file={pdf} />);
    expect(await screen.findByRole("img", { name: "Page 1 of 2 of report.pdf" })).toBeTruthy();
    expect(screen.getByRole("img", { name: "Page 2 of 2 of report.pdf" })).toBeTruthy();
    expect(files.apiFiles).toHaveBeenCalledWith(
      "readArtifact",
      { threadId: "t-1", sha256: SHA, download: false },
      expect.anything(),
    );
    expect(document.querySelector('[data-slot="file-preview-truncated"]')).toBeNull();
  });

  it("says so when the file could not be read, and keeps the download", async () => {
    files.apiFiles.mockImplementation(() => refusedFile("not found"));
    render(<KeptFileCard file={pdf} />);
    await waitFor(() =>
      expect(document.querySelector('[data-slot="file-preview-error"]')).not.toBeNull(),
    );
    expect(screen.getByRole("button", { name: "Download report.pdf" })).toBeTruthy();
  });

  it("says so when the bytes are no PDF", async () => {
    files.apiFiles.mockImplementation(() => fileFrames("not a pdf"));
    render(<KeptFileCard file={pdf} />);
    await waitFor(() =>
      expect(document.querySelector('[data-slot="file-preview-error"]')).not.toBeNull(),
    );
  });

  it("is the card alone over the size limit: the file is not read", async () => {
    render(<KeptFileCard file={{ ...pdf, size: 11 * 1024 * 1024 }} />);
    expect(document.querySelector('[data-slot="file-preview"]')).toBeNull();
    expect(files.apiFiles).not.toHaveBeenCalled();
  });
});

describe("a spreadsheet", () => {
  it("shows the first rows of the first sheet as a table", async () => {
    files.apiFiles.mockImplementation(() => fileFrames(bytes("stock.xlsx")));
    render(<KeptFileCard file={sheet} />);
    const table = await screen.findByRole("table", { name: "Stock" });
    const rows = within(table).getAllByRole("row");
    expect(rows).toHaveLength(8);
    expect(
      within(rows[1] as HTMLElement)
        .getAllByRole("cell")
        .map((c) => c.textContent),
    ).toEqual(["item 1", "1", "2"]);
    expect(document.querySelector('[data-slot="file-preview-truncated"]')).toBeNull();
  });

  it("says 'first N of M' when the sheet is longer than the cap", async () => {
    files.apiFiles.mockImplementation(() => fileFrames(bytes("stock.xlsx")));
    render(<KeptFileCard file={sheet} previewLimits={{ maxRows: 3 }} />);
    const table = await screen.findByRole("table", { name: "Stock" });
    expect(within(table).getAllByRole("row")).toHaveLength(3);
    expect(screen.getByText(/Showing the first 3 of 8 rows/)).toBeTruthy();
  });

  it("puts text from the file in cells as text, never as markup", async () => {
    const XLSX = await import("xlsx");
    const ws = XLSX.utils.aoa_to_sheet([['<img src=x onerror="alert(1)">']]);
    const wb = XLSX.utils.book_new();
    XLSX.utils.book_append_sheet(wb, ws, "S");
    const data = new Uint8Array(XLSX.write(wb, { type: "array", bookType: "xlsx" }));
    files.apiFiles.mockImplementation(() => fileFrames(data));
    render(<KeptFileCard file={sheet} />);
    const table = await screen.findByRole("table");
    expect(table.querySelector("img")).toBeNull();
    expect(table.textContent).toContain('<img src=x onerror="alert(1)">');
  });
});

describe("a file with a preview of its own", () => {
  it("is not read twice: a CSV stays a text preview", async () => {
    files.apiFiles.mockImplementation(() => fileFrames("a,b\n1,2\n"));
    render(
      <KeptFileCard file={file({ filename: "a.csv", mimeType: "text/csv", preview: "text" })} />,
    );
    await waitFor(() => expect(document.querySelector('[data-slot="file-text"]')).not.toBeNull());
    expect(document.querySelector('[data-slot="file-preview"]')).toBeNull();
  });
});
