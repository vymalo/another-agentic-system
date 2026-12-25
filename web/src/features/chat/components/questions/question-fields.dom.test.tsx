// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { type ReactNode, useState } from "react";
import { afterEach, describe, expect, it } from "vitest";
import { type Draft, firstDraft } from "@/features/chat/lib/questions/draft";
import type { Question } from "@/features/chat/lib/questions/set";
import { ChoiceField } from "./choice-field";
import type { FieldProps } from "./field-props";
import { DateField, NumberField, TextField } from "./typed-field";

afterEach(cleanup);

const base = { id: "q", prompt: "Which?", required: true };

/** A field with its draft held, as the stepper holds it, and the draft it holds now shown for the test to read. */
function Held<K extends Question["kind"]>({
  question,
  field,
}: {
  question: FieldProps<K>["question"];
  field: (p: FieldProps<K>) => ReactNode;
}) {
  const [draft, setDraft] = useState(firstDraft(question));
  return (
    <>
      {field({
        question,
        draft,
        onChange: (p) => setDraft((d) => ({ ...d, ...p })),
        invalid: false,
        describedBy: undefined,
      })}
      <output data-testid="draft">{JSON.stringify(draft)}</output>
    </>
  );
}
const draft = (): Draft => JSON.parse(screen.getByTestId("draft").textContent ?? "{}");

const options = (n: number, recommended = -1) =>
  Array.from({ length: n }, (_, i) => ({
    id: `o${i}`,
    label: `Option ${i}`,
    ...(i === recommended ? { recommended: true } : {}),
  }));

describe("the field of a single or multiple question", () => {
  it("chooses one option at a time, and the recommended one is marked in words", () => {
    const question: Extract<Question, { kind: "single" }> = {
      ...base,
      kind: "single",
      options: options(3, 1),
    };
    render(<Held question={question} field={(p) => <ChoiceField {...p} />} />);
    expect(screen.getByText("Recommended")).toBeTruthy();
    expect(draft().choices).toEqual(["o1"]);
    fireEvent.click(screen.getByRole("radio", { name: /Option 2/ }));
    expect(draft().choices).toEqual(["o2"]);
  });

  it("shows the code of an option in its tile, and says it with the option", () => {
    const code = "retry(3, || fetch(url))";
    const [first, ...rest] = options(2);
    const question: Extract<Question, { kind: "single" }> = {
      ...base,
      kind: "single",
      options: [{ id: "o0", label: "Option 0", ...first, code }, ...rest],
    };
    render(<Held question={question} field={(p) => <ChoiceField {...p} />} />);
    const said = screen.getByText(code);
    expect(said.tagName).toBe("CODE");
    expect(screen.getByRole("radio", { name: /Option 0/ }).getAttribute("aria-describedby")).toBe(
      said.id,
    );
    expect(
      screen.getByRole("radio", { name: /Option 1/ }).getAttribute("aria-describedby"),
    ).toBeNull();
  });

  it("offers Other beside the options, and choosing it leaves the options of a single question", () => {
    const question: Extract<Question, { kind: "single" }> = {
      ...base,
      kind: "single",
      options: options(2, 0),
    };
    render(<Held question={question} field={(p) => <ChoiceField {...p} />} />);
    fireEvent.click(screen.getByRole("radio", { name: "Other" }));
    expect(draft()).toMatchObject({ choices: [], other: "" });
    fireEvent.change(screen.getByLabelText("Your own answer to Which?"), {
      target: { value: "Mine" },
    });
    expect(draft().other).toBe("Mine");
    fireEvent.click(screen.getByRole("radio", { name: /Option 1/ }));
    expect(draft()).toMatchObject({ choices: ["o1"], other: null });
  });

  it("toggles the options of a multiple question, and keeps Other beside them", () => {
    const question: Extract<Question, { kind: "multiple" }> = {
      ...base,
      kind: "multiple",
      options: options(3),
    };
    render(<Held question={question} field={(p) => <ChoiceField {...p} />} />);
    fireEvent.click(screen.getByRole("checkbox", { name: /Option 0/ }));
    fireEvent.click(screen.getByRole("checkbox", { name: /Option 2/ }));
    fireEvent.click(screen.getByRole("checkbox", { name: "Other" }));
    expect(draft()).toMatchObject({ choices: ["o0", "o2"], other: "" });
    fireEvent.click(screen.getByRole("checkbox", { name: /Option 0/ }));
    expect(draft().choices).toEqual(["o2"]);
  });

  it("adds a search field past 8 options, and what is chosen stays in the list", () => {
    const question: Extract<Question, { kind: "single" }> = {
      ...base,
      kind: "single",
      options: options(9, 0),
    };
    render(<Held question={question} field={(p) => <ChoiceField {...p} />} />);
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "option 7" } });
    expect(screen.getAllByRole("radio").map((r) => (r as HTMLInputElement).checked)).toEqual([
      true, // Option 0, chosen
      false, // Option 7
      false, // Other
    ]);
  });

  it("has no search field for 8 options or fewer", () => {
    const question: Extract<Question, { kind: "single" }> = {
      ...base,
      kind: "single",
      options: options(8),
    };
    render(<Held question={question} field={(p) => <ChoiceField {...p} />} />);
    expect(screen.queryByRole("searchbox")).toBeNull();
  });
});

describe("the fields of a text, a number and a date question", () => {
  it("a text question is a line, or a box when it is multiline", () => {
    const line: Extract<Question, { kind: "text" }> = {
      ...base,
      kind: "text",
      multiline: false,
      maxLength: 20,
    };
    const { unmount } = render(<Held question={line} field={(p) => <TextField {...p} />} />);
    expect(screen.getByRole("textbox", { name: "Which?" }).tagName).toBe("INPUT");
    unmount();
    const box: Extract<Question, { kind: "text" }> = { ...line, multiline: true };
    render(<Held question={box} field={(p) => <TextField {...p} />} />);
    const area = screen.getByRole("textbox", { name: "Which?" });
    expect(area.tagName).toBe("TEXTAREA");
    fireEvent.change(area, { target: { value: "hello" } });
    expect(draft().text).toBe("hello");
  });

  it("a number question keeps what was typed, as text, and shows the unit", () => {
    const question: Extract<Question, { kind: "number" }> = {
      ...base,
      kind: "number",
      unit: "EUR",
    };
    render(<Held question={question} field={(p) => <NumberField {...p} />} />);
    fireEvent.change(screen.getByRole("textbox", { name: "Which?" }), {
      target: { value: "12.50" },
    });
    expect(draft().text).toBe("12.50");
    expect(screen.getByText("EUR")).toBeTruthy();
  });

  it("a date question is a day with the question's bounds", () => {
    const question: Extract<Question, { kind: "date" }> = {
      ...base,
      kind: "date",
      min: "2026-11-16",
      max: "2026-11-27",
    };
    render(<Held question={question} field={(p) => <DateField {...p} />} />);
    const day = screen.getByLabelText<HTMLInputElement>("Which?");
    expect([day.type, day.min, day.max]).toEqual(["date", "2026-11-16", "2026-11-27"]);
    fireEvent.change(day, { target: { value: "2026-11-20" } });
    expect(draft().text).toBe("2026-11-20");
  });

  it("says a bad answer to a screen reader, by the line that explains it", () => {
    const question: Extract<Question, { kind: "number" }> = { ...base, kind: "number" };
    render(
      <NumberField
        question={question}
        draft={firstDraft(question)}
        onChange={() => {}}
        invalid
        describedBy="why"
      />,
    );
    const box = screen.getByRole("textbox", { name: "Which?" });
    expect(box.getAttribute("aria-invalid")).toBe("true");
    expect(box.getAttribute("aria-describedby")).toBe("why");
  });
});
