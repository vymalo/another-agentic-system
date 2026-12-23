"use client";

import { Loader2Icon } from "lucide-react";
import { type FormEvent, useCallback, useId, useLayoutEffect, useRef, useState } from "react";
import { InlineStatus } from "@/components/inline-status";
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { api, problemMessage } from "@/lib/api/client";
import { signOutNow } from "@/lib/api/session";
import type { ApiAccountErased } from "@/lib/api/types";
import { navigation } from "@/lib/auth/navigation";

/** The words, one place: the menu item, the dialog and the tests read them. */
export const DELETE_ACCOUNT_LABEL = "Delete my account";

/** What no call can erase, in the closed words of the contract (`AccountErased.notErased`), said in plain words. */
const NOT_ERASED: Record<string, string> = {
  backups: "Backups of the service, until the operator's retention ends.",
  agent_store: "What an agent keeps in its own store of its context.",
  model_provider: "What the model provider saw of your conversations.",
  identity_provider: "Your account at the identity provider.",
};

/** The orchestrator's fixed words for a platform it cannot ask to delete cloud agents: a 503 with no code. */
const PLATFORM_UNAVAILABLE = "the platform is unavailable";

type State =
  | { phase: "idle" }
  | { phase: "erasing" }
  | { phase: "refused"; code: string | null; message: string }
  | { phase: "erased"; answer: ApiAccountErased };

const codeOf = (error: unknown): string | null =>
  typeof error === "object" && error !== null && "code" in error
    ? String((error as { code: unknown }).code)
    : null;

/** The day a date is kept until, as the date alone (the answer is an instant; the day is what a person reads). */
const dayOf = (iso: string): string => (iso.length >= 10 ? iso.slice(0, 10) : iso);

/** The refusal of the erase, in words; the server's own where it says more than a code can (a job that works, a block). */
function refusal(status: number, code: string | null, error: unknown): string {
  if (code === "confirmation_mismatch") {
    return "That is not the key of your account. Nothing was erased.";
  }
  // a blocked person is told the server's one fixed sentence, not that their roles are short (the block is not a role)
  if (code === "account_busy" || code === "person_blocked") return problemMessage(error);
  // The agents go first (ADR 0131), so none of the person's content has gone. Another 503 can come after a part has.
  if (status === 503 && code === null && problemMessage(error) === PLATFORM_UNAVAILABLE) {
    return (
      "Your cloud agents could not be deleted, so none of your chats or other data was erased. " +
      "Your schedules are stopped, and an agent already deleted stays deleted. Try again later."
    );
  }
  if (status === 403) return "Your roles do not let you delete your account.";
  if (status === 404) {
    return "There is no account to erase here. It is already gone, or this service does not erase accounts.";
  }
  return `Could not delete the account: ${problemMessage(error)}`;
}

/**
 * Deleting the account erases everything of the person's (ADR 0098), so the dialog says what goes and that it cannot be
 * undone before anything is sent, and asks for the key of the account typed again. The answer says what was erased and
 * what no call can erase, and the person leaves by it: the account is gone, so **Sign out** is the only way on. Nothing
 * the person typed is kept past this component, and nothing of the answer is written to a log. Mounted once per open
 * (give it a `key`): `onClose` is told when the person gives up.
 */
export function DeleteAccountDialog({ user, onClose }: { user: string; onClose: () => void }) {
  const [typed, setTyped] = useState("");
  const [state, setState] = useState<State>({ phase: "idle" });
  const field = useRef<HTMLInputElement | null>(null);
  const fieldId = useId();
  const noteId = useId();
  const erasing = state.phase === "erasing";
  const refused = state.phase === "refused";

  // The focus moves in the commit that shows the field (a callback ref: the dialog is in a portal, which mounts its
  // content after the commit of this component, so an effect of this component would find nothing) and again in the
  // commit that shows a refusal. A passive effect runs later, and a screen reader or a test that reacts to the new
  // field can see the old focus for a moment.
  const focusOnMount = useCallback((el: HTMLInputElement | null) => {
    field.current = el;
    el?.focus();
  }, []);
  useLayoutEffect(() => {
    if (state.phase === "refused") field.current?.focus();
  }, [state.phase]);

  const leave = () => {
    // with no sign-in to end (a local run) the page goes to the start, where nobody is known any more
    if (signOutNow() === "none") navigation.go("/");
  };

  const erase = async () => {
    const confirm = typed.trim().toLowerCase();
    if (!confirm || erasing) return;
    setState({ phase: "erasing" });
    try {
      const { data, error, response } = await api.deleteAccount({ account: user, confirm });
      if (response.ok && data) {
        setTyped("");
        setState({ phase: "erased", answer: data });
        return;
      }
      setState({
        phase: "refused",
        code: codeOf(error),
        message: refusal(response.status, codeOf(error), error),
      });
    } catch (e) {
      setState({ phase: "refused", code: null, message: refusal(0, null, e) });
    }
  };

  if (state.phase === "erased") {
    return <ErasedDialog answer={state.answer} onLeave={leave} />;
  }
  return (
    <AlertDialog
      open
      onOpenChange={(open) => {
        if (!open && !erasing) onClose();
      }}
    >
      <AlertDialogContent
        data-slot="delete-account-dialog"
        // The field was focused in the commit that showed it. A dialog over another one (the thread list of a phone is a
        // sheet that traps the focus) is taken from it until Radix has paused that trap, so Radix's own focus on open
        // goes to the field too, and not to Cancel.
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          field.current?.focus();
        }}
      >
        <AlertDialogHeader>
          <AlertDialogTitle>Delete your account?</AlertDialogTitle>
          <AlertDialogDescription asChild>
            <div className="flex flex-col gap-2">
              <p className="font-medium text-foreground">This cannot be undone.</p>
              <p>It erases, for good:</p>
              <ul className="ms-5 list-disc space-y-0.5">
                <li>all your chats, with their files and share links</li>
                <li>your tool servers and their keys, and your link to GitHub</li>
                <li>your schedules, prompts, saved teams, devices and settings</li>
                <li>any cloud agents you made</li>
              </ul>
              <p>
                Counts of what you used stay for a time, without your name. Backups and your account
                at the identity provider are not erased by this. The next screen says what is left.
              </p>
            </div>
          </AlertDialogDescription>
        </AlertDialogHeader>
        <form
          className="flex flex-col gap-2"
          onSubmit={(event: FormEvent) => {
            event.preventDefault();
            void erase();
          }}
        >
          <Label htmlFor={fieldId}>Type the key of your account to confirm</Label>
          <p id={noteId} className="text-sm text-muted-foreground">
            Your key is <span className="font-medium text-foreground">{user}</span>.
          </p>
          <Input
            id={fieldId}
            ref={focusOnMount}
            value={typed}
            disabled={erasing}
            autoComplete="off"
            autoCapitalize="none"
            spellCheck={false}
            aria-describedby={noteId}
            aria-invalid={refused && state.code === "confirmation_mismatch" ? true : undefined}
            onChange={(event) => setTyped(event.target.value)}
          />
          {refused ? (
            <InlineStatus tone="error" role="alert">
              {state.message}
            </InlineStatus>
          ) : null}
          <AlertDialogFooter>
            <AlertDialogCancel disabled={erasing}>Cancel</AlertDialogCancel>
            <Button type="submit" variant="destructive" disabled={erasing || typed.trim() === ""}>
              {erasing ? (
                <Loader2Icon aria-hidden="true" className="motion-safe:animate-spin" />
              ) : null}
              {erasing ? "Deleting…" : DELETE_ACCOUNT_LABEL}
            </Button>
          </AlertDialogFooter>
        </form>
      </AlertDialogContent>
    </AlertDialog>
  );
}

/** What was erased and what was not, and the one way on. Closing it by any means signs the person out. */
function ErasedDialog({ answer, onLeave }: { answer: ApiAccountErased; onLeave: () => void }) {
  // a callback ref, for the same reason as the field of the dialog before it
  const done = useRef<HTMLButtonElement | null>(null);
  const focusOnMount = useCallback((el: HTMLButtonElement | null) => {
    done.current = el;
    el?.focus();
  }, []);
  return (
    <AlertDialog open onOpenChange={(open) => !open && onLeave()}>
      <AlertDialogContent
        data-slot="account-erased-dialog"
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          done.current?.focus();
        }}
      >
        <AlertDialogHeader>
          <AlertDialogTitle>Your account is deleted</AlertDialogTitle>
          <AlertDialogDescription asChild>
            <div className="flex flex-col gap-2">
              <p>
                {answer.threadsErased === 1
                  ? "1 chat was erased."
                  : `${answer.threadsErased} chats were erased.`}
                {answer.filesPending > 0
                  ? ` The files of ${answer.filesPending === 1 ? "1 chat are" : `${answer.filesPending} chats are`} still being erased.`
                  : ""}
              </p>
              {answer.keptUntil ? (
                <p>
                  Counts of what you used, without your name, are kept until{" "}
                  {dayOf(answer.keptUntil)}.
                </p>
              ) : null}
              {answer.notErased.length > 0 ? (
                <>
                  <p className="text-foreground">Not erased:</p>
                  <ul className="ms-5 list-disc space-y-0.5">
                    {answer.notErased.map((word) => (
                      <li key={word}>{NOT_ERASED[word] ?? word}</li>
                    ))}
                  </ul>
                </>
              ) : null}
              {answer.identityNote ? <p>{answer.identityNote}</p> : null}
            </div>
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <Button ref={focusOnMount} type="button" onClick={onLeave}>
            Sign out
          </Button>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
