// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { KeptFile } from "@/features/chat/lib/files";

/*
 * A kept file (ADR 0133): a file is a procedure of the API, so no link can carry it. In every deployment the page reads it
 * through the session and shows an object URL that is revoked with the component.
 */
const files = vi.hoisted(() => ({ apiFiles: vi.fn(), publicFiles: vi.fn() }));
vi.mock("@/lib/api/client", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/lib/api/client")>()),
  apiFiles: files.apiFiles,
  publicFiles: files.publicFiles,
}));

import { fileFrames, refusedFile } from "@/features/chat/lib/file-testing";
import { SourcesView } from "@/features/panel/components/sources-tab";
import { KeptFileCard } from "./kept-file-card";

const SHA = "a".repeat(64);
const ROUTE = `/api/threads/t-1/artifacts/${SHA}`;
const PNG_BYTES = new Uint8Array([137, 80, 78, 71]);
const image: KeptFile = {
  sha256: SHA,
  href: ROUTE,
  size: 2048,
  filename: "chart.png",
  name: "chart",
  mimeType: "image/png",
  preview: "image",
};

const created: string[] = [];
const revoked: string[] = [];
let counter = 0;
beforeEach(() => {
  counter = 0;
  created.length = 0;
  revoked.length = 0;
  URL.createObjectURL = () => {
    const url = `blob:http://app.test/${++counter}`;
    created.push(url);
    return url;
  };
  URL.revokeObjectURL = (url: string) => void revoked.push(url);
  files.apiFiles.mockReset();
  files.publicFiles.mockReset();
  files.apiFiles.mockImplementation(() => fileFrames(PNG_BYTES, { mediaType: "image/png" }));
  files.publicFiles.mockImplementation(() => fileFrames(PNG_BYTES, { mediaType: "image/png" }));
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("an image", () => {
  it("is read through the session and shown from an object URL, never from the route", async () => {
    render(<KeptFileCard file={image} />);
    const img = await screen.findByRole("img", { name: "chart.png" });
    expect(img.getAttribute("src")).toBe("blob:http://app.test/1");
    expect(files.apiFiles).toHaveBeenCalledWith(
      "readArtifact",
      { threadId: "t-1", sha256: SHA, download: false },
      expect.anything(),
    );
    expect(document.querySelector(`[src="${ROUTE}"], [href="${ROUTE}"]`)).toBeNull();
  });

  it("revokes the object URL when the card goes", async () => {
    const { unmount } = render(<KeptFileCard file={image} />);
    await screen.findByRole("img", { name: "chart.png" });
    unmount();
    expect(revoked).toEqual(["blob:http://app.test/1"]);
  });

  it("says so when the file could not be read, and keeps the download", async () => {
    files.apiFiles.mockImplementation(() => refusedFile("not found"));
    render(<KeptFileCard file={image} />);
    await waitFor(() =>
      expect(document.querySelector('[data-slot="file-image-error"]')).not.toBeNull(),
    );
    expect(screen.getByRole("button", { name: "Download chart.png" })).toBeTruthy();
  });

  it("downloads by reading the attachment and saving it: no link to the route, no navigation to a blob", async () => {
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (
      this: HTMLAnchorElement,
    ) {
      expect(this.getAttribute("download")).toBe("chart.png");
      expect(this.getAttribute("href")).toMatch(/^blob:/);
    });
    render(<KeptFileCard file={image} />);
    await screen.findByRole("img", { name: "chart.png" });
    files.apiFiles.mockClear();
    fireEvent.click(screen.getByRole("button", { name: "Download chart.png" }));
    await waitFor(() => expect(click).toHaveBeenCalledTimes(1));
    expect(files.apiFiles.mock.calls[0]?.[0]).toBe("readArtifact");
    expect(files.apiFiles.mock.calls[0]?.[1]).toMatchObject({ download: true });
  });

  it("a download that failed says so by its shape and its words, not by a colour: a retry, named 'it failed, try again'", async () => {
    render(<KeptFileCard file={image} />);
    await screen.findByRole("img", { name: "chart.png" });
    const shape = (el: HTMLElement) => el.querySelector("svg")?.getAttribute("class") ?? "";
    expect(shape(screen.getByRole("button", { name: "Download chart.png" }))).toContain(
      "lucide-download",
    );
    files.apiFiles.mockImplementation(() => refusedFile("offline"));
    fireEvent.click(screen.getByRole("button", { name: "Download chart.png" }));
    const again = await screen.findByRole("button", {
      name: "Download chart.png (it failed, try again)",
    });
    expect(shape(again)).toContain("lucide-rotate-ccw");
    expect(shape(again)).not.toContain("lucide-download");
  });

  it("reads a text file's preview through the session", async () => {
    files.apiFiles.mockImplementation(() =>
      fileFrames("hello <b>text</b>", { mediaType: "text/plain" }),
    );
    render(
      <KeptFileCard
        file={{ ...image, preview: "text", mimeType: "text/plain", filename: "n.txt" }}
      />,
    );
    expect(await screen.findByText("hello <b>text</b>")).toBeTruthy();
    expect(files.apiFiles.mock.calls[0]?.[0]).toBe("readArtifact");
  });
});

describe("a file of a public share link", () => {
  it("is read by the public procedure, with no token", async () => {
    const href = `/api/public/shared/${"t".repeat(43)}/artifacts/${SHA}`;
    render(<KeptFileCard file={{ ...image, href }} />);
    await screen.findByRole("img", { name: "chart.png" });
    expect(files.publicFiles).toHaveBeenCalledWith(
      "readPublicSharedArtifact",
      { token: "t".repeat(43), sha256: SHA, download: false },
      expect.anything(),
    );
    expect(files.apiFiles).not.toHaveBeenCalled();
  });
});

describe("the Sources tab", () => {
  const source = (over: object) => ({
    key: `file:${SHA}`,
    kind: "file" as const,
    title: "chart.png",
    detail: "2.0 KB · image/png",
    href: ROUTE,
    kept: true as const,
    preview: "image" as const,
    turns: [{ id: "turn-1", number: 1 }],
    ...over,
  });
  const view = (...items: ReturnType<typeof source>[]) =>
    render(<SourcesView groups={[{ id: "files", label: "Files", items }]} onShowTurn={() => {}} />);

  it("opens an image inside the app, in a dialog, from an object URL, and has no link to the route", async () => {
    view(source({}));
    expect(document.querySelector(`a[href="${ROUTE}"]`)).toBeNull();
    fireEvent.click(document.querySelector('[data-slot="source-open"]') as HTMLElement);
    const img = await screen.findByAltText("chart.png");
    expect(img.getAttribute("src")).toMatch(/^blob:/);
    expect(screen.getByRole("dialog")).toBeTruthy();
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    await waitFor(() => expect(revoked.length).toBeGreaterThan(0));
  });

  it("downloads anything else instead of opening it", async () => {
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
    view(source({ title: "export.zip", preview: undefined }));
    fireEvent.click(document.querySelector('[data-slot="source-open"]') as HTMLElement);
    await waitFor(() => expect(click).toHaveBeenCalledTimes(1));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(files.apiFiles.mock.calls[0]?.[1]).toMatchObject({ download: true });
  });

  it("opens a public reader's file the same way, and has no link to it", () => {
    const href = `/api/public/shared/${"t".repeat(43)}/artifacts/${SHA}`;
    view(source({ href }));
    expect(document.querySelector(`a[href="${href}"]`)).toBeNull();
    expect(document.querySelector('[data-slot="source-open"]')).not.toBeNull();
  });
});

describe("the icon of a kept file says what kind of file it is", () => {
  const file = (over: Partial<KeptFile>): KeptFile => ({
    sha256: SHA,
    href: ROUTE,
    size: 12,
    name: "result",
    preview: null,
    ...over,
  });
  const shape = () =>
    document.querySelector('[data-slot="file-card"] > div > span svg')?.getAttribute("class") ?? "";

  it.each([
    [
      { filename: "results.json", mimeType: "application/json", preview: "text" as const },
      "json",
      "lucide-file-json",
    ],
    [
      { filename: "table.csv", mimeType: "text/csv", preview: "text" as const },
      "table",
      "lucide-file-spreadsheet",
    ],
    [{ filename: "src.tar.gz", mimeType: "application/gzip" }, "archive", "lucide-file-archive"],
    [
      { filename: "main.rs", mimeType: "text/x-rust", preview: "text" as const },
      "code",
      "lucide-file-code",
    ],
    [{ filename: "notes.pdf", mimeType: "application/pdf" }, "text", "lucide-file-text"],
    [{ filename: "blob.bin" }, "file", "lucide-file"],
  ])("%j is %s", (over, kind, icon) => {
    render(<KeptFileCard file={file(over)} />);
    expect(document.querySelector('[data-slot="file-card"]')?.getAttribute("data-file-kind")).toBe(
      kind,
    );
    expect(shape().split(" ")).toContain(icon);
    // the words stay: the name, and the size and type beside it
    expect(screen.getByText("12 bytes", { exact: false })).toBeTruthy();
  });
});
