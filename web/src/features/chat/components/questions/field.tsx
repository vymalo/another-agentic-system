"use client";

import type { ReactNode } from "react";
import { ChoiceField } from "./choice-field";
import type { FieldProps } from "./field-props";
import { FileField } from "./file-field";
import { DateField, NumberField, TextField } from "./typed-field";

/**
 * The field of a question, drawn by its kind. The list of kinds is closed (`set.ts` refuses a set with another), so this
 * switch is exhaustive: a kind added to the contract fails to compile here.
 */
export function Field(props: FieldProps): ReactNode {
  const { question } = props;
  switch (question.kind) {
    case "single":
    case "multiple":
      return <ChoiceField {...(props as FieldProps<"single" | "multiple">)} question={question} />;
    case "text":
      return <TextField {...(props as FieldProps<"text">)} question={question} />;
    case "number":
      return <NumberField {...(props as FieldProps<"number">)} question={question} />;
    case "date":
      return <DateField {...(props as FieldProps<"date">)} question={question} />;
    case "file":
      return <FileField {...(props as FieldProps<"file">)} question={question} />;
  }
}
