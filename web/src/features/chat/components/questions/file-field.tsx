"use client";

import { type ReactNode, useId } from "react";
import { useThreadView } from "@/features/chat/components/thread-view";
import { useThreadFilesList } from "@/features/chat/hooks/use-thread-files";
import type { KeptFile } from "@/features/chat/lib/files";
import { fileIdOf, matchesType } from "@/features/chat/lib/questions/files";
import type { FieldProps } from "./field-props";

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

/**
 * A `file` question. The answer is the ids of files of this thread (`file-<thread>-<sha256>`), so what the person can
 * attach is what the thread already keeps, and that is what is listed, narrowed to the types the question allows. The page
 * has no upload of its own yet.
 */
export function FileField({ question, draft, onChange }: FieldProps<"file">): ReactNode {
  const { threadId } = useThreadView();
  const kept = useThreadFilesList();
  const files = threadId ? kept.filter((f) => matchesType(f.mimeType, question.mediaTypes)) : [];
  if (files.length === 0) {
    return (
      <p data-slot="question-no-files" className="text-sm text-muted-foreground">
        {question.required
          ? "This thread holds no file of the kind asked for, so this question cannot be answered here."
          : `This thread holds no file of the kind asked for (${question.mediaTypes.join(", ")}). You can skip it.`}
      </p>
    );
  }
  const full = draft.files.length >= question.maxFiles;
  return (
    <div className="flex flex-col gap-2">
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
    </div>
  );
}
