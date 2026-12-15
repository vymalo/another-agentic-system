import { Label } from "@/components/ui/label";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";

export const LEVEL_WORDS = {
  all: "Everything: when a thread needs me and when it ends",
  needs_you: "Only when a thread needs me",
  off: "Nothing",
  inherit: "As my setting says",
} as const;

/** A level as a labelled native select: keyboard and screen-reader friendly with no more code. */
export function LevelSelect<L extends keyof typeof LEVEL_WORDS>({
  id,
  label,
  value,
  options,
  onChange,
  disabled,
}: {
  id: string;
  label: string;
  value: L;
  options: readonly L[];
  onChange: (level: L) => void;
  disabled?: boolean;
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <Label htmlFor={id}>{label}</Label>
      <NativeSelect
        id={id}
        value={value}
        disabled={disabled ?? false}
        onChange={(event) => onChange(event.target.value as L)}
      >
        {options.map((level) => (
          <NativeSelectOption key={level} value={level}>
            {LEVEL_WORDS[level]}
          </NativeSelectOption>
        ))}
      </NativeSelect>
    </div>
  );
}
