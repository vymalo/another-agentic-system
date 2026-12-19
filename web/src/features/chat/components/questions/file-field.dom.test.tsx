// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { type ReactNode, useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { KeptFile } from "@/features/chat/lib/files";
import { type Draft, firstDraft } from "@/features/chat/lib/questions/draft";
import type { Question } from "@/features/chat/lib/questions/set";
import { MAX_UPLOAD_BYTES } from "@/features/chat/lib/questions/upload";
import { ThreadViewProvider } from "../thread-view";
import { FileField } from "./file-field";

const upload = vi.fn();
let kept: readonly KeptFile[] = [];
vi.mock("@/lib/api/client", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/lib/api/client")>()),
  apiUpload: (...a: unknown[]) => upload(...a),
}));
vi.mock("@/features/chat/hooks/use-thread-files", () => ({ useThreadFilesList: () => kept }));

afterEach(cleanup);
beforeEach(() => {
  upload.mockReset();
  kept = [];
});

const SHA = "a".repeat(64);
const question = (over: Partial<Extract<Question, { kind: "file" }>> = {}) =>
  ({
    id: "q",
    prompt: "Which picture?",
    required: true,
    kind: "file",
    mediaTypes: ["image/*"],
    maxFiles: 1,
    ...over,
  }) as Extract<Question, { kind: "file" }>;

function Held({
  q,
  threadId = "t1",
}: {
  q: Extract<Question, { kind: "file" }>;
  threadId?: string;
}): ReactNode {
  const [draft, setDraft] = useState<Draft>(firstDraft(q));
  return (
    <ThreadViewProvider value={{ state: "working", waiting: true, agentId: "a", threadId }}>
      <FileField
        question={q}
        draft={draft}
        onChange={(p) => setDraft((d) => ({ ...d, ...p }))}
        invalid={false}
        describedBy={undefined}
      />
      <output data-testid="draft">{JSON.stringify(draft)}</output>
    </ThreadViewProvider>
  );
}
const files = (): string[] => JSON.parse(screen.getByTestId("draft").textContent ?? "{}").files;
const pick = (file: File) =>
  fireEvent.change(screen.getByLabelText(/Upload a file/), { target: { files: [file] } });
const png = (size = 3) => new File([new Uint8Array(size)], "dot.png", { type: "image/png" });

describe("the file field's upload", () => {
  it("sends the file through the route and chooses what the server kept, by its id", async () => {
    upload.mockResolvedValue({
      data: { sha256: SHA, size: 3, mediaType: "image/png", filename: "dot.png", url: "/u" },
      response: { ok: true, status: 200 },
    });
    render(<Held q={question()} />);
    pick(png());
    expect(await screen.findByRole("status")).toBeTruthy();
    await waitFor(() => expect(files()).toEqual([`file-t1-${SHA}`]));
    const [args] = upload.mock.calls[0] as [Record<string, unknown>];
    expect(args).toMatchObject({ threadId: "t1", mediaType: "image/png", filename: "dot.png" });
    expect((args.data as Uint8Array).length).toBe(3);
    // the file is listed and ticked
    const box = screen.getByRole("checkbox", { name: /dot\.png/ }) as HTMLInputElement;
    expect(box.checked).toBe(true);
  });

  it("refuses a file over the limit before sending it, and says so", async () => {
    render(<Held q={question()} />);
    pick(png(MAX_UPLOAD_BYTES + 1));
    expect((await screen.findByRole("alert")).textContent).toMatch(/10 MiB/);
    expect(upload).not.toHaveBeenCalled();
    expect(files()).toEqual([]);
  });

  it("refuses a type the question does not ask for", async () => {
    render(<Held q={question()} />);
    pick(new File(["x"], "a.txt", { type: "text/plain" }));
    expect((await screen.findByRole("alert")).textContent).toMatch(/image\/\*/);
    expect(upload).not.toHaveBeenCalled();
  });

  it("says what the server refused, in words, and keeps the answer as it was", async () => {
    upload.mockResolvedValue({
      error: { status: 400, code: "too_large", detail: "over" },
      response: { ok: false, status: 400 },
    });
    render(<Held q={question()} />);
    pick(png());
    expect((await screen.findByRole("alert")).textContent).toMatch(/over the limit/);
    expect(files()).toEqual([]);
  });

  it("says a failure of the server's own, with its words", async () => {
    upload.mockResolvedValue({
      error: { status: 503, detail: "the store is down" },
      response: { ok: false, status: 503 },
    });
    render(<Held q={question()} />);
    pick(png());
    expect((await screen.findByRole("alert")).textContent).toMatch(/the store is down/);
  });

  it("says a call that could not be made", async () => {
    upload.mockRejectedValue(new TypeError("Failed to fetch"));
    render(<Held q={question()} />);
    pick(png());
    expect((await screen.findByRole("alert")).textContent).toMatch(/Failed to fetch/);
  });

  it("does not choose a file whose kept type is not one the question allows", async () => {
    upload.mockResolvedValue({
      data: { sha256: SHA, size: 3, mediaType: "application/octet-stream", url: "/u" },
      response: { ok: true, status: 200 },
    });
    render(<Held q={question()} />);
    pick(new File([new Uint8Array(3)], "dot.png", { type: "" }));
    expect((await screen.findByRole("alert")).textContent).toMatch(/application\/octet-stream/);
    expect(files()).toEqual([]);
  });

  it("offers the upload beside the files the thread holds, and stops at the most the question takes", () => {
    kept = [
      {
        sha256: SHA,
        href: "/h",
        size: 1,
        name: "n",
        filename: "held.png",
        mimeType: "image/png",
        preview: null,
      },
    ];
    render(<Held q={question()} />);
    fireEvent.click(screen.getByRole("checkbox", { name: /held\.png/ }));
    expect((screen.getByLabelText(/Upload a file/) as HTMLInputElement).disabled).toBe(true);
  });

  it("is there when the thread holds no file yet", () => {
    render(<Held q={question()} />);
    expect(screen.getByLabelText(/Upload a file/)).toBeTruthy();
  });
});
