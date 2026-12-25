/**
 * The question set of `questions/v1` (docs/api/questions-v1.md, section 3), as an interrupt carries it in
 * `metadata["vymalo.questions"]`. Pure: this reads what arrived and never trusts it. A set that breaks a rule of the
 * contract is not read at all (fail closed, ADR 0008): the page then offers the composer, as it does for any wait.
 */

/** The key of an interrupt's metadata that holds the set (`orch-agui-projection`, `QUESTIONS_KEY`). */
export const QUESTIONS_KEY = "vymalo.questions";

/**
 * The key of the set as the agent asked it, with the `code` of its options (`QUESTIONS_WITH_CODE_KEY`): there only when an
 * option has one. The set of `QUESTIONS_KEY` then holds the code in the question's description, for a client that does not
 * read `code`; this page does.
 */
export const QUESTIONS_WITH_CODE_KEY = "vymalo.questionsWithCode";

/** The limits the page reads a set by (section 4). */
export const MAX_QUESTIONS = 8;
export const MAX_OPTIONS = 20;
export const TEXT_LIMIT = 2000;

export type Option = {
  id: string;
  label: string;
  description?: string;
  recommended?: boolean;
  /** The lines the option stands for, plain text. */
  code?: string;
};

type Base = { id: string; prompt: string; description?: string; required: boolean };

export type Question =
  | (Base & { kind: "single"; options: Option[] })
  | (Base & { kind: "multiple"; options: Option[]; min?: number; max?: number })
  | (Base & { kind: "text"; multiline: boolean; maxLength: number })
  | (Base & { kind: "number"; min?: string; max?: string; step?: string; unit?: string })
  | (Base & { kind: "date"; min?: string; max?: string })
  | (Base & { kind: "file"; mediaTypes: string[]; maxFiles: number });

export type QuestionKind = Question["kind"];

export type QuestionSet = {
  askId: string;
  title?: string;
  intro?: string;
  questions: Question[];
};

type Rec = Record<string, unknown>;
const isRecord = (v: unknown): v is Rec => typeof v === "object" && v !== null && !Array.isArray(v);
const str = (v: unknown): string | undefined => (typeof v === "string" && v !== "" ? v : undefined);
const whole = (v: unknown): number | undefined =>
  typeof v === "number" && Number.isInteger(v) ? v : undefined;
/** A bound the contract spells as a decimal string; a bare number is read as its text. */
const decimal = (v: unknown): string | undefined =>
  typeof v === "string" ? str(v) : typeof v === "number" ? String(v) : undefined;

function readOptions(v: unknown): Option[] | undefined {
  if (!Array.isArray(v) || v.length < 2 || v.length > MAX_OPTIONS) return undefined;
  const options: Option[] = [];
  for (const o of v) {
    if (!isRecord(o)) return undefined;
    const id = str(o.id);
    const label = str(o.label);
    if (!id || !label) return undefined;
    const description = str(o.description);
    const code = str(o.code);
    options.push({
      id,
      label,
      ...(description ? { description } : {}),
      ...(o.recommended === true ? { recommended: true } : {}),
      ...(code ? { code } : {}),
    });
  }
  return new Set(options.map((o) => o.id)).size === options.length ? options : undefined;
}

function readQuestion(v: unknown): Question | undefined {
  if (!isRecord(v)) return undefined;
  const id = str(v.id);
  const prompt = str(v.prompt);
  if (!id || !prompt) return undefined;
  const description = str(v.description);
  const base = {
    id,
    prompt,
    required: v.required !== false,
    ...(description ? { description } : {}),
  };
  switch (v.kind) {
    case "single": {
      const options = readOptions(v.options);
      return options ? { ...base, kind: "single", options } : undefined;
    }
    case "multiple": {
      const options = readOptions(v.options);
      if (!options) return undefined;
      const min = whole(v.min);
      const max = whole(v.max);
      return {
        ...base,
        kind: "multiple",
        options,
        ...(min !== undefined ? { min } : {}),
        ...(max !== undefined ? { max } : {}),
      };
    }
    case "text":
      return {
        ...base,
        kind: "text",
        multiline: v.multiline === true,
        maxLength: Math.min(whole(v.maxLength) ?? TEXT_LIMIT, TEXT_LIMIT),
      };
    case "number": {
      const [min, max, step] = [decimal(v.min), decimal(v.max), decimal(v.step)];
      const unit = str(v.unit);
      return {
        ...base,
        kind: "number",
        ...(min ? { min } : {}),
        ...(max ? { max } : {}),
        ...(step ? { step } : {}),
        ...(unit ? { unit } : {}),
      };
    }
    case "date": {
      const [min, max] = [str(v.min), str(v.max)];
      return { ...base, kind: "date", ...(min ? { min } : {}), ...(max ? { max } : {}) };
    }
    case "file": {
      const types = Array.isArray(v.mediaTypes) ? v.mediaTypes.map(str) : [];
      if (types.length === 0 || types.some((t) => t === undefined)) return undefined;
      return {
        ...base,
        kind: "file",
        mediaTypes: types as string[],
        maxFiles: whole(v.maxFiles) ?? 1,
      };
    }
    default:
      return undefined; // the list of kinds is closed
  }
}

/** The set an interrupt's metadata carries, or undefined when there is none or it is not of this contract. */
export function readSet(metadata: unknown): QuestionSet | undefined {
  if (!isRecord(metadata)) return undefined;
  return readOne(metadata[QUESTIONS_WITH_CODE_KEY]) ?? readOne(metadata[QUESTIONS_KEY]);
}

function readOne(set: unknown): QuestionSet | undefined {
  if (!isRecord(set) || set.v !== 1) return undefined;
  const askId = str(set.askId);
  if (!askId || !Array.isArray(set.questions)) return undefined;
  if (set.questions.length < 1 || set.questions.length > MAX_QUESTIONS) return undefined;
  const questions = set.questions.map(readQuestion);
  if (questions.some((q) => q === undefined)) return undefined;
  const read = questions as Question[];
  if (new Set(read.map((q) => q.id)).size !== read.length) return undefined;
  const title = str(set.title);
  const intro = str(set.intro);
  return { askId, ...(title ? { title } : {}), ...(intro ? { intro } : {}), questions: read };
}

/** The id of the one question that stands for a wait with no set (`docs/api/questions-v1/2-answers-and-helpers.md`, section 8). */
export const TEXT_QUESTION_ID = "answer";

/** Whether the set is the one `text` question a wait with no set gets: the box answers it as well as the stepper. */
export const isTextSet = (set: QuestionSet): boolean =>
  set.questions.length === 1 &&
  set.questions[0]?.id === TEXT_QUESTION_ID &&
  set.questions[0].kind === "text" &&
  set.title === undefined;
