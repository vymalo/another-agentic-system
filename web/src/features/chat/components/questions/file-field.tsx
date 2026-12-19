"use client";

import { type ReactNode, useId, useRef, useState } from "react";
import { useThreadView } from "@/features/chat/components/thread-view";
import { useThreadFilesList } from "@/features/chat/hooks/use-thread-files";
import type { KeptFile } from "@/features/chat/lib/files";
import { fileIdOf, matchesType } from "@/features/chat/lib/questions/files";
import { uploadProblem, uploadRefusal } from "@/features/chat/lib/questions/upload";
import { apiUpload, problemMessage } from "@/lib/api/client";

import type { FieldProps } from "./field-props";

/**
 * What this page uploaded, by thread. No event of the log names an uploaded file yet (docs/api/attachments/what-is-not-built.md),
 * so the thread's own list does not hold it: the page remembers it, so that the file is still listed and chosen when the person
 * goes back to the question, and is gone with the page.
 */
const uploaded = new Map<string, readonly KeptFile[]>();

/** The file the route kept, as the list of this field draws it. */
const keptOf = (a: {
  sha256: string;
  size: number;
  mediaType: string;
  filename?: string | undefined;
  url: string;
}): KeptFile => ({
  sha256: a.sha256,
  href: a.url,
  size: a.size,
  name: a.filename ?? a.sha256.slice(0, 8),
  mimeType: a.mediaType,
  preview: null,
  ...(a.filename !== undefined ? { filename: a.filename } : {}),
});

function FileTile({
  file,
  id,
  checked,
  disabled,
  onChange,
}: {
  file: KeptFile;
  id: string;
  checked: boolean;
  disabled: boolean;
  onChange: () => void;
}): ReactNode {
  const box = useId();
  return (
    <li
      data-slot="question-file"
      className="relative flex min-h-11 gap-3 rounded-lg border bg-background px-3 py-2.5 text-sm has-[:checked]:border-brand has-[:checked]:bg-brand/5 has-[:focus-visible]:ring-3 has-[:focus-visible]:ring-ring/50 has-[:disabled]:opacity-60"
    >
      <input
        id={box}
        type="checkbox"
        value={id}
        checked={checked}
        disabled={disabled}
        onChange={onChange}
        className="mt-0.5 size-4 shrink-0 accent-brand"
      />
      <label
        htmlFor={box}
        className="min-w-0 font-medium [overflow-wrap:anywhere] after:absolute after:inset-0 after:content-['']"
      >
        {file.filename ?? file.name}
        <span className="ms-2 text-xs font-normal text-muted-foreground">
          {file.mimeType ?? "file"}
        </span>
      </label>
    </li>
  );
}

/** The control that sends a file to the thread: a native file input, its progress and what went wrong, in words. */
function Upload({
  disabled,
  mediaTypes,
  threadId,
  onKept,
}: {
  disabled: boolean;
  mediaTypes: readonly string[];
  threadId: string;
  onKept: (file: KeptFile) => void;
}): ReactNode {
  const input = useId();
  const note = useId();
  const ref = useRef<HTMLInputElement>(null);
  const [sending, setSending] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  async function send(file: File): Promise<void> {
    setProblem(null);
    const refused = uploadProblem(file, mediaTypes);
    if (refused) return void setProblem(refused);
    setSending(file.name);
    try {
      const data = new Uint8Array(await file.arrayBuffer());
      const out = await apiUpload({
        threadId,
        data,
        ...(file.type ? { mediaType: file.type } : {}),
        ...(file.name ? { filename: file.name } : {}),
      });
      if (out.error)
        return void setProblem(uploadRefusal(out.error.code, problemMessage(out.error)));
      if (!matchesType(out.data.mediaType, mediaTypes)) {
        // the type is read from the bytes: it may not be the one the browser declared
        return void setProblem(
          `The file was kept as ${out.data.mediaType}, and this question asks for ${mediaTypes.join(", ")}.`,
        );
      }
      onKept(keptOf(out.data));
    } catch (e) {
      setProblem(`The file could not be sent. ${problemMessage(e)}`);
    } finally {
      setSending(null);
      if (ref.current) ref.current.value = "";
    }
  }

  return (
    <div data-slot="question-upload" className="flex flex-col gap-1.5">
      <label htmlFor={input} className="text-sm font-medium">
        Upload a file
        <span className="ms-2 text-xs font-normal text-muted-foreground">
          up to 10 MiB, {mediaTypes.join(", ")}
        </span>
      </label>
      <input
        ref={ref}
        id={input}
        type="file"
        accept={mediaTypes.join(",")}
        disabled={disabled || sending !== null}
        aria-describedby={problem ? note : undefined}
        onChange={(e) => {
          const file = e.currentTarget.files?.[0];
          if (file) void send(file);
        }}
        className="block w-full min-w-0 text-sm text-muted-foreground file:me-3 file:min-h-11 file:cursor-pointer file:rounded-md file:border file:bg-background file:px-3 file:text-sm file:font-medium file:text-foreground focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-ring/50 disabled:opacity-60"
      />
      {sending !== null ? (
        <p role="status" className="flex items-center gap-2 text-sm text-muted-foreground">
          <progress aria-label="Uploading" className="h-1.5 w-24 shrink-0" />
          <span className="[overflow-wrap:anywhere]">Sending {sending}...</span>
        </p>
      ) : null}
      {problem ? (
        <p id={note} role="alert" className="text-sm text-destructive [overflow-wrap:anywhere]">
          {problem}
        </p>
      ) : null}
    </div>
  );
}

/**
 * A `file` question. The answer is the ids of files of this thread (`file-<thread>-<sha256>`), so what the person can
 * attach is what the thread already keeps, narrowed to the types the question allows, and what the person sends here: the
 * file goes to the thread through `uploadAttachment`, and the id of what the server kept is chosen. Naming an uploaded file in
 * a message is not on the wire yet (docs/api/attachments/the-message-side-planned.md), so only an answer carries it.
 */
export function FileField({ question, draft, onChange }: FieldProps<"file">): ReactNode {
  const { threadId } = useThreadView();
  const kept = useThreadFilesList();
  const [mine, setMine] = useState<readonly KeptFile[]>(() =>
    threadId ? (uploaded.get(threadId) ?? []) : [],
  );
  const held = new Set(kept.map((f) => f.sha256));
  const files = threadId
    ? [...kept, ...mine.filter((f) => !held.has(f.sha256))].filter((f) =>
        matchesType(f.mimeType, question.mediaTypes),
      )
    : [];
  const full = draft.files.length >= question.maxFiles;
  const keep = (file: KeptFile): void => {
    if (!threadId) return;
    const next = [...(uploaded.get(threadId) ?? []).filter((f) => f.sha256 !== file.sha256), file];
    uploaded.set(threadId, next);
    setMine(next);
    const id = fileIdOf(threadId, file.sha256);
    if (!draft.files.includes(id)) onChange({ files: [...draft.files, id] });
  };
  const upload = threadId ? (
    <Upload disabled={full} mediaTypes={question.mediaTypes} threadId={threadId} onKept={keep} />
  ) : null;
  if (files.length === 0) {
    return (
      <div className="flex flex-col gap-3">
        <p data-slot="question-no-files" className="text-sm text-muted-foreground">
          {question.required
            ? "This thread holds no file of the kind asked for yet. Upload one below."
            : `This thread holds no file of the kind asked for (${question.mediaTypes.join(", ")}). Upload one below, or skip it.`}
        </p>
        {upload}
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-3">
      <ul aria-label={question.prompt} className="flex flex-col gap-2">
        {files.map((f) => {
          const id = fileIdOf(threadId as string, f.sha256);
          const checked = draft.files.includes(id);
          return (
            <FileTile
              key={f.sha256}
              file={f}
              id={id}
              checked={checked}
              disabled={full && !checked}
              onChange={() =>
                onChange({
                  files: checked ? draft.files.filter((x) => x !== id) : [...draft.files, id],
                })
              }
            />
          );
        })}
      </ul>
      <p className="text-xs text-muted-foreground">
        {question.maxFiles === 1 ? "Pick one file." : `Pick up to ${question.maxFiles} files.`}
      </p>
      {upload}
    </div>
  );
}
