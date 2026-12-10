// @vitest-environment jsdom
import { cleanup, configure, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { loadGolden, THREAD_ID } from "@/features/chat/lib/agui/testing";
import { fileFrames, refusedFile } from "@/features/chat/lib/file-testing";
import { TEXT_PREVIEW_BYTES } from "@/features/chat/lib/files";
import { resetSeq, stubLayout } from "../surface/testing";
import { artifactFrame, card, HREF, mount, play, SHA } from "./files-testing";

// a file is read through the API (ADR 0133): `reads.answer` is what the next reads get, a PNG unless a test says otherwise
const reads = vi.hoisted(() => ({
  answer: undefined as undefined | (() => AsyncGenerator<import("@/lib/api/rpc").FileFrame>),
  asked: [] as { name: string; args: Record<string, unknown> }[],
}));
vi.mock("@/lib/api/client", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/lib/api/client")>()),
  apiFiles: (name: string, args: Record<string, unknown>) => {
    reads.asked.push({ name, args });
    return (
      reads.answer ??
      (() => fileFrames(new Uint8Array([137, 80, 78, 71]), { mediaType: "image/png" }))
    )();
  },
}));

configure({ asyncUtilTimeout: 10_000 });
beforeAll(stubLayout);
beforeEach(() => {
  resetSeq();
  reads.answer = undefined;
  reads.asked.length = 0;
  URL.createObjectURL = () => "blob:http://app.test/1";
  URL.revokeObjectURL = () => undefined;
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});
afterAll(() => vi.restoreAllMocks());

describe("the card of a file the agent made", () => {
  it("shows the name, the size, a download and the picture, from the golden's own href", async () => {
    const m = mount();
    await play(m, loadGolden("file"));
    await waitFor(() => expect(card()).toBeTruthy());
    expect(document.querySelectorAll('[data-slot="file-card"]')).toHaveLength(1);
    expect(
      within(card()).getByText("chart.png", { selector: '[data-slot="file-name"]' }),
    ).toBeTruthy();
    expect(within(card()).getByText("70 bytes · image/png")).toBeTruthy();

    // download: a button that reads the file and saves it; no link names the file
    expect(within(card()).getByRole("button", { name: "Download chart.png" })).toBeTruthy();
    expect(within(card()).queryByRole("link")).toBeNull();

    // the picture: an <img src> of an object URL of the file the API read, named by its file name
    const img = (await within(card()).findByRole("img", { name: "chart.png" })) as HTMLImageElement;
    expect(img.getAttribute("src")).toBe("blob:http://app.test/1");
    expect(reads.asked[0]).toMatchObject({ name: "readArtifact", args: { sha256: SHA } });
    expect(document.querySelector(`[src="${HREF}"], [href="${HREF}"]`)).toBeNull();
    expect(img.getAttribute("referrerpolicy")).toBe("no-referrer");
    // a picture is a picture: no inline markup, no object, no frame
    expect(card().querySelector("svg:not([aria-hidden]), object, embed, iframe")).toBeNull();
    m.agent.stop();
  });

  it("a broken picture says so, and the download stays", async () => {
    const m = mount();
    await play(m, loadGolden("file"));
    await waitFor(() => expect(card()).toBeTruthy());
    fireEvent.error(await within(card()).findByRole("img", { name: "chart.png" }));
    expect(within(card()).getByText(/The image could not be shown/)).toBeTruthy();
    expect(within(card()).queryByRole("img")).toBeNull();
    expect(within(card()).getByRole("button", { name: /Download/ })).toBeTruthy();
    m.agent.stop();
  });

  it("an image without a file name is named by a generic sentence", async () => {
    const frames = loadGolden("file").map((f) => {
      const content = (f.event as { content?: Record<string, unknown> }).content;
      if (content?.filename) delete content.filename;
      return f;
    });
    const m = mount();
    await play(m, frames);
    await waitFor(() => expect(card()).toBeTruthy());
    expect(await within(card()).findByRole("img", { name: "File from the agent" })).toBeTruthy();
    // the card is titled by the artifact's own name instead
    expect(within(card()).getByText("chart", { selector: '[data-slot="file-name"]' })).toBeTruthy();
    m.agent.stop();
  });

  it("a file the store did not keep is the old card (its words), and no download", async () => {
    const m = mount();
    await play(m, [
      ...loadGolden("file").slice(0, 8),
      artifactFrame({ kind: "file", name: "huge.bin", mimeType: "application/octet-stream" }, 40),
    ]);
    await waitFor(() => expect(screen.getByText("huge.bin")).toBeTruthy());
    expect(screen.queryByRole("button", { name: /Download/ })).toBeNull();
    m.agent.stop();
  });

  it("an attachment-only file is the card alone: no picture, no preview, a download", async () => {
    const sha = "5".repeat(64);
    const m = mount();
    await play(m, [
      ...loadGolden("file").filter((f) => f.id === undefined || f.id < 3),
      artifactFrame(
        {
          kind: "file",
          name: "export",
          mimeType: "application/zip",
          href: `/api/threads/${THREAD_ID}/artifacts/${sha}`,
          sha256: sha,
          size: 3 * 1024 * 1024,
          filename: "export.zip",
          preview: null,
        },
        3,
      ),
    ]);
    await waitFor(() => expect(card()).toBeTruthy());
    expect(card().getAttribute("data-preview")).toBe("none");
    expect(within(card()).getByText("3.0 MB · application/zip")).toBeTruthy();
    expect(card().querySelector("img, pre")).toBeNull();
    expect(within(card()).getByRole("button", { name: "Download export.zip" })).toBeTruthy();
    m.agent.stop();
  });

  it("a file name from the agent is text: markup in it is shown as characters", async () => {
    const hostile = '<img src=x onerror="alert(1)">.png';
    const frames = loadGolden("file").map((f) => {
      const content = (f.event as { content?: Record<string, unknown> }).content;
      if (content?.filename) content.filename = hostile;
      return f;
    });
    const m = mount();
    await play(m, frames);
    await waitFor(() => expect(card()).toBeTruthy());
    expect(within(card()).getByText(hostile, { selector: '[data-slot="file-name"]' })).toBeTruthy();
    await within(card()).findByRole("img"); // the file's own picture
    expect(card().querySelectorAll("img")).toHaveLength(1);
    m.agent.stop();
  });
});

describe("the preview of a text file", () => {
  const SHA_TEXT = "7".repeat(64);
  const textFile = (over: Record<string, unknown> = {}) =>
    artifactFrame(
      {
        kind: "file",
        name: "notes",
        mimeType: "text/plain",
        href: `/api/threads/${THREAD_ID}/artifacts/${SHA_TEXT}`,
        sha256: SHA_TEXT,
        size: 12,
        filename: "notes.txt",
        preview: "text",
        ...over,
      },
      3,
    );
  const run = () => [
    ...loadGolden("file").filter((f) => f.id === undefined || f.id < 3),
    textFile(),
  ];

  it("is read through the file's reference, and drawn as text: markup is shown as characters", async () => {
    const body = '<script>alert(1)</script>\n<img src=x onerror="alert(2)">';
    reads.answer = () => fileFrames(body, { mediaType: "text/plain" });
    const m = mount();
    await play(m, run());
    await waitFor(() => expect(document.querySelector('[data-slot="file-text"]')).toBeTruthy());
    const pre = document.querySelector('[data-slot="file-text"]') as HTMLElement;
    expect(pre.textContent).toBe(body);
    expect(pre.querySelector("script, img")).toBeNull();
    expect(reads.asked.filter((r) => r.args.sha256 === SHA_TEXT).map((r) => r.name)).toEqual([
      "readArtifact",
    ]);
    expect(within(card()).queryByRole("img")).toBeNull();
    expect(within(card()).getByRole("button", { name: "Download notes.txt" })).toBeTruthy();
    m.agent.stop();
  });

  it("is cut at 64 KiB, and says so", async () => {
    reads.answer = () =>
      fileFrames("x".repeat(TEXT_PREVIEW_BYTES + 1000), { mediaType: "text/plain", piece: 8192 });
    const m = mount();
    await play(m, [...run().slice(0, -1), textFile({ size: TEXT_PREVIEW_BYTES + 1000 })]);
    await waitFor(() => expect(document.querySelector('[data-slot="file-text"]')).toBeTruthy());
    expect(
      (document.querySelector('[data-slot="file-text"]') as HTMLElement).textContent,
    ).toHaveLength(TEXT_PREVIEW_BYTES);
    expect(screen.getByText(/Showing the first 64 KiB of 65\.0 KB/)).toBeTruthy();
    m.agent.stop();
  });

  it("a file that cannot be read says so, and keeps its download", async () => {
    reads.answer = () => refusedFile("not found");
    const m = mount();
    await play(m, run());
    await waitFor(() =>
      expect(document.querySelector('[data-slot="file-text-error"]')).toBeTruthy(),
    );
    expect(within(card()).getByRole("button", { name: /Download notes\.txt/ })).toBeTruthy();
    m.agent.stop();
  });
});
