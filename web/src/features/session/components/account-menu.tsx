"use client";

import {
  BellIcon,
  CalendarClockIcon,
  ChartNoAxesColumnIcon,
  ChevronsUpDownIcon,
  KeyRoundIcon,
  LinkIcon,
  LogOutIcon,
  ScrollTextIcon,
  ShieldIcon,
  Trash2Icon,
  UsersIcon,
  WrenchIcon,
} from "lucide-react";
import Link from "next/link";
import { useRef, useState } from "react";
import { InlineStatus } from "@/components/inline-status";
import { ThemeMenu, ThemeRadioGroup } from "@/components/theme/theme-menu";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { useLanguages, usePromptsConfig } from "@/features/chat/hooks/use-ui-config";
import { KEYS_LABEL } from "@/features/keys/lib/keys";
import { LINKS_LABEL } from "@/features/links/lib/links";
import { useMe } from "@/features/me/hooks/use-me";
import { holds } from "@/features/me/lib/access";
import { canSignOut, signOutNow } from "@/lib/api/session";
import { SIGN_OUT_FAILED } from "@/lib/auth/sign-out-failed";
import { useBrowserAuth } from "@/lib/auth/use-browser-auth";
import { useSignOutFailed } from "@/lib/auth/use-sign-out-failed";
import { languageName } from "@/lib/language";
import { useAdminLink } from "@/lib/platform/use-admin-link";
import { useLanguage } from "@/lib/use-language";
import { DELETE_ACCOUNT_LABEL, DeleteAccountDialog } from "./delete-account-dialog";

/** The words, one place: the menu, the no-access screen and the tests read them. */
export const SIGN_OUT_LABEL = "Sign out";
export const USAGE_LABEL = "Usage";
export const TOOL_SERVERS_LABEL = "My tool servers";
export const PROMPTS_LABEL = "My prompts";
export const SCHEDULES_LABEL = "My schedules";
export const NOTIFICATIONS_LABEL = "Notifications";
export const TEAMS_LABEL = "My teams";
export const LANGUAGE_LABEL = "Language";
export const ADMIN_LABEL = "Admin";

/** Whether this deployment has a sign-in to end; it is known once the page has asked (`useBrowserAuth`). */
export function useCanSignOut(): boolean {
  const cfg = useBrowserAuth();
  return cfg !== undefined && canSignOut();
}

/**
 * The interface languages the deployment offers, as a group of radio items, to go inside a menu: one per offered
 * tag, drawn by its own name (the interface is not translated, so the names are in their own language:
 * `lib/language.ts`), the stored one checked, and choosing one puts it on `<html lang>` at once and keeps the menu
 * open. The send path reads that attribute unchanged, so the next message carries the new tag (`locale/v1`).
 */
export function LanguageRadioGroup() {
  const [chosen, setChosen] = useLanguage();
  const languages = useLanguages();
  return (
    <>
      <DropdownMenuLabel id="language-group-label">{LANGUAGE_LABEL}</DropdownMenuLabel>
      <DropdownMenuRadioGroup
        aria-labelledby="language-group-label"
        // nothing chosen yet is no check at all: the page is drawn in the export's own tag, which is not offered
        value={chosen ?? ""}
        onValueChange={setChosen}
      >
        {languages.map((tag) => (
          <DropdownMenuRadioItem
            key={tag}
            value={tag}
            // the person sees the page change; the menu stays until they are done
            onSelect={(event) => event.preventDefault()}
            className="items-center py-1.5"
            // the name is in its own language: a screen reader says it in that language
            lang={tag}
          >
            {languageName(tag)}
          </DropdownMenuRadioItem>
        ))}
      </DropdownMenuRadioGroup>
    </>
  );
}

/**
 * The person at the foot of the sidebar: who they are (`GET /api/me`) and a menu with **Usage** (the page of what they used this month, ADR 0065),
 * **My schedules** (what the orchestrator sends for them, and when), **My tool servers** (the MCP servers they add for themselves, ADR 0046; only for a person whose roles hold `tools.user.add`, as `GET /api/me`
 * says; the page answers for itself when it is opened by its address without it) and **Sign out**. In
 * browser mode it revokes the refresh token, deletes this browser's key and session and ends the
 * issuer's session (ADR 0054, decision 11); with an edge it goes to oauth2-proxy's sign-out. The **Theme** group
 * (System, Light, Dark; this device's choice, `lib/theme.ts`) and the **Language** group (the deployment's
 * interface languages, ADR 0085; also this device's, `lib/language.ts`) are in it. With neither a person to show
 * nor a sign-in to end (a local run without an edge) the footer holds the theme button alone: the language is a
 * person's setting and its home is this menu, so it is not in that footer.
 */
export function AccountMenu() {
  const me = useMe();
  const signOut = useCanSignOut();
  const admin = useAdminLink();
  // the library is offered when the deployment has one (`prompts` of the configuration): owning prompts needs no permission
  const hasPrompts = usePromptsConfig() !== undefined;
  const [leaving, setLeaving] = useState(false);
  const failed = useSignOutFailed();
  const [deleting, setDeleting] = useState(false);
  // the dialog opens once the menu has closed: the menu moves the focus as it goes (to its own box, then to its button),
  // and a dialog that opened before would have lost the focus it took
  const toDialog = useRef(false);
  const person = me.status === "ready" ? me.me : null;
  // while `/api/me` is on its way: nothing, rather than a placeholder that turns into the person
  if (me.status === "loading") return null;
  // nobody to show and no sign-in to end (a local run): the one thing left to offer is the theme
  if (!person && !signOut) {
    return (
      <div data-slot="theme" className="flex shrink-0 justify-end border-t px-2 py-2">
        <ThemeMenu />
      </div>
    );
  }
  const email = person?.email ?? person?.user;
  const title = person?.name ?? email ?? "Your account";
  const initial = (title.trim()[0] ?? "?").toUpperCase();
  return (
    <div data-slot="account" className="shrink-0 border-t px-2 py-2">
      {/* not modal: axe reports the buttons around a modal menu as aria-hidden yet focusable (DESIGN.md "Which menus are modal") */}
      <DropdownMenu modal={false}>
        <Tooltip>
          <TooltipTrigger asChild>
            <DropdownMenuTrigger asChild>
              <Button
                type="button"
                variant="ghost"
                aria-label={`Account: ${email ?? title}`}
                className="h-12 w-full justify-start gap-2.5 rounded-xl px-2 text-start hover:bg-sidebar-accent/70"
              >
                <span
                  aria-hidden="true"
                  className="flex size-8 shrink-0 items-center justify-center rounded-full bg-brand/15 text-sm font-medium text-foreground"
                >
                  {initial}
                </span>
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="truncate text-sm font-medium text-foreground">{title}</span>
                  {email && email !== title ? (
                    <span className="truncate text-xs text-muted-foreground">{email}</span>
                  ) : null}
                </span>
                <ChevronsUpDownIcon aria-hidden="true" className="size-4 text-muted-foreground" />
              </Button>
            </DropdownMenuTrigger>
          </TooltipTrigger>
          <TooltipContent side="top">
            {email ? `Signed in as ${email}` : "Your account"}
          </TooltipContent>
        </Tooltip>
        <DropdownMenuContent
          side="top"
          align="start"
          className="w-(--radix-dropdown-menu-trigger-width)"
          onCloseAutoFocus={(event) => {
            if (!toDialog.current) return;
            toDialog.current = false;
            event.preventDefault();
            setDeleting(true);
          }}
        >
          {email ? (
            <>
              <DropdownMenuLabel className="truncate font-normal">
                Signed in as <span className="font-medium text-foreground">{email}</span>
              </DropdownMenuLabel>
              <DropdownMenuSeparator />
            </>
          ) : null}
          {/* no permission gates it: the route answers for the person who asks, and for nobody else (ADR 0065) */}
          <DropdownMenuItem asChild>
            <Link href="/usage" className="text-foreground no-underline">
              <ChartNoAxesColumnIcon aria-hidden="true" />
              {USAGE_LABEL}
            </Link>
          </DropdownMenuItem>
          {hasPrompts ? (
            <DropdownMenuItem asChild>
              <Link href="/prompts" className="text-foreground no-underline">
                <ScrollTextIcon aria-hidden="true" />
                {PROMPTS_LABEL}
              </Link>
            </DropdownMenuItem>
          ) : null}
          {/* no permission gates the page: a deployment without schedules answers it in words (a 404 of the list) */}
          <DropdownMenuItem asChild>
            <Link href="/schedules" className="text-foreground no-underline">
              <CalendarClockIcon aria-hidden="true" />
              {SCHEDULES_LABEL}
            </Link>
          </DropdownMenuItem>
          {/* no permission gates the page: a person whose role was withdrawn can still revoke what they made, and a deployment without keys answers in words (a 404 of the list) */}
          <DropdownMenuItem asChild>
            <Link href="/keys" className="text-foreground no-underline">
              <KeyRoundIcon aria-hidden="true" />
              {KEYS_LABEL}
            </Link>
          </DropdownMenuItem>
          {/* no permission gates the page: unlinking needs none, and a deployment that links no accounts answers in words; starting a link is the one thing `account.link` gates, on the page */}
          <DropdownMenuItem asChild>
            <Link href="/links" className="text-foreground no-underline">
              <LinkIcon aria-hidden="true" />
              {LINKS_LABEL}
            </Link>
          </DropdownMenuItem>
          {/* a deployment that sends no push answers the page in words */}
          <DropdownMenuItem asChild>
            <Link href="/notifications" className="text-foreground no-underline">
              <BellIcon aria-hidden="true" />
              {NOTIFICATIONS_LABEL}
            </Link>
          </DropdownMenuItem>
          {/* a deployment without team presets answers the page in words (a 404 of the list) */}
          <DropdownMenuItem asChild>
            <Link href="/teams" className="text-foreground no-underline">
              <UsersIcon aria-hidden="true" />
              {TEAMS_LABEL}
            </Link>
          </DropdownMenuItem>
          {person && holds(person, "tools.user.add") ? (
            <DropdownMenuItem asChild>
              <Link href="/tools" className="text-foreground no-underline">
                <WrenchIcon aria-hidden="true" />
                {TOOL_SERVERS_LABEL}
              </Link>
            </DropdownMenuItem>
          ) : null}
          {/* only where the deployment has a Platform API that lets this person read agents (ADR 0045); not prefetched, so the chat loads nothing of the area */}
          {admin ? (
            <DropdownMenuItem asChild>
              <Link href="/admin" prefetch={false} className="text-foreground no-underline">
                <ShieldIcon aria-hidden="true" />
                {ADMIN_LABEL}
              </Link>
            </DropdownMenuItem>
          ) : null}
          <DropdownMenuSeparator />
          <ThemeRadioGroup />
          <LanguageRadioGroup />
          {/* the capability is the permission `GET /api/me` lists (ADR 0098): no role holds it by default, and the procedure refuses whoever lacks it */}
          {person && holds(person, "account.delete") ? (
            <DropdownMenuItem
              className="text-destructive focus:text-destructive [&_svg]:text-destructive"
              onSelect={() => {
                toDialog.current = true;
              }}
            >
              <Trash2Icon aria-hidden="true" />
              {DELETE_ACCOUNT_LABEL}
            </DropdownMenuItem>
          ) : null}
          {signOut ? <DropdownMenuSeparator /> : null}
          {signOut ? (
            <DropdownMenuItem
              disabled={leaving && !failed}
              onSelect={() => {
                if (signOutNow() !== "none") setLeaving(true);
              }}
            >
              <LogOutIcon aria-hidden="true" />
              {SIGN_OUT_LABEL}
            </DropdownMenuItem>
          ) : null}
        </DropdownMenuContent>
      </DropdownMenu>
      {failed ? (
        <InlineStatus tone="error" role="alert">
          {SIGN_OUT_FAILED}
        </InlineStatus>
      ) : null}
      {person && deleting ? (
        <DeleteAccountDialog user={person.user} onClose={() => setDeleting(false)} />
      ) : null}
    </div>
  );
}

/** **Sign out** as a button of its own (the no-access screen: "signed in with the wrong account"). Nothing where there is no sign-in to end. */
export function SignOutButton() {
  const signOut = useCanSignOut();
  const [leaving, setLeaving] = useState(false);
  const failed = useSignOutFailed();
  if (!signOut) return null;
  return (
    <>
      <Button
        type="button"
        variant="outline"
        disabled={leaving && !failed}
        onClick={() => {
          if (signOutNow() !== "none") setLeaving(true);
        }}
      >
        <LogOutIcon aria-hidden="true" />
        {SIGN_OUT_LABEL}
      </Button>
      {failed ? (
        <InlineStatus tone="error" role="alert">
          {SIGN_OUT_FAILED}
        </InlineStatus>
      ) : null}
    </>
  );
}
