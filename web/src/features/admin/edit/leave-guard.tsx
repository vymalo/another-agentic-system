"use client";

import { useRouter } from "next/navigation";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";

export const LEAVE_TITLE = "Leave without saving?";

/**
 * Asks before unsaved changes are lost: a link of the app, the browser's back, a reload or a closed tab.
 *
 * Back cannot be refused once it has happened, so while there are changes a second history entry for the same page
 * is kept on top: the first back lands on the same page, where the question is asked.
 */
export function useLeaveGuard(dirty: boolean) {
  const router = useRouter();
  const [going, setGoing] = useState<{ href: string } | "back" | null>(null);
  const extra = useRef(false);
  const changed = useRef(dirty);
  changed.current = dirty;

  const stack = useCallback(() => {
    window.history.pushState(window.history.state, "", window.location.href);
    extra.current = true;
  }, []);

  /** Goes to `href`, taking the extra entry away first. */
  const leave = useCallback(
    (href: string) => {
      changed.current = false;
      if (!extra.current) return router.replace(href);
      extra.current = false;
      window.addEventListener("popstate", () => router.replace(href), { once: true });
      window.history.back();
    },
    [router],
  );

  useEffect(() => {
    if (dirty && !extra.current) stack();
  }, [dirty, stack]);

  useEffect(() => {
    const unload = (event: BeforeUnloadEvent) => {
      if (changed.current) event.preventDefault();
    };
    const popped = () => {
      if (!extra.current) return;
      extra.current = false;
      if (changed.current) setGoing("back");
      else window.history.back();
    };
    const clicked = (event: MouseEvent) => {
      if (!changed.current || event.defaultPrevented || event.button !== 0) return;
      if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
      const link = (event.target as Element).closest?.("a[href]") as HTMLAnchorElement | null;
      if (!link || link.target === "_blank" || link.origin !== window.location.origin) return;
      event.preventDefault();
      event.stopPropagation();
      setGoing({ href: `${link.pathname}${link.search}` });
    };
    window.addEventListener("beforeunload", unload);
    window.addEventListener("popstate", popped);
    document.addEventListener("click", clicked, true);
    return () => {
      window.removeEventListener("beforeunload", unload);
      window.removeEventListener("popstate", popped);
      document.removeEventListener("click", clicked, true);
    };
  }, []);

  const stay = () => {
    if (going === "back") stack();
    setGoing(null);
  };
  const go = () => {
    changed.current = false;
    if (going === "back") window.history.back();
    else if (going) leave(going.href);
    setGoing(null);
  };

  const dialog = (
    <AlertDialog open={going !== null} onOpenChange={(open) => (open ? undefined : stay())}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{LEAVE_TITLE}</AlertDialogTitle>
          <AlertDialogDescription>What you changed here would be lost.</AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Stay</AlertDialogCancel>
          <AlertDialogAction
            onClick={(event) => {
              event.preventDefault();
              go();
            }}
          >
            Leave
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
  return { dialog, leave };
}
