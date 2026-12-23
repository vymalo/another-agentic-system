import { InlineStatus } from "@/components/inline-status";
import { openSignIn } from "@/lib/api/session";
import { PERMISSION_AGENTS_READ, PlatformError } from "@/lib/platform/client";

/** The words, one place: the screens and the tests read them. */
export const UNREACHABLE_LINE = "The Platform API cannot be reached.";
export const UNAVAILABLE_LINE = "The Platform API cannot answer right now.";
export const SIGNED_OUT_LINE = "The Platform API did not accept your sign-in.";
export const noSuchLine = (what: string) => `There is no ${what} of that name.`;
export const NO_AGENT_LINE = noSuchLine("agent");
export const NO_ACCESS_LINE = "You do not have access to this part of the admin area.";

/** Why an admin screen has nothing to show, with what there is to do about it. */
export function PlatformProblem({
  error,
  retry,
  what = "agent",
}: {
  error: unknown;
  retry: () => void;
  /** What a 404 says is missing. */
  what?: string;
}) {
  const again = { label: "Try again", onClick: retry };
  const kind = error instanceof PlatformError ? error.kind : "failed";
  if (error instanceof PlatformError && error.slug === "not-found") {
    return <InlineStatus role="status">{noSuchLine(what)}</InlineStatus>;
  }
  if (kind === "forbidden") {
    const needed = (error as PlatformError).permission ?? PERMISSION_AGENTS_READ;
    return <NoAccess permission={needed} />;
  }
  if (kind === "unauthorized") {
    return (
      <InlineStatus
        role="status"
        action={{
          label: "Sign in",
          // a deployment with no sign-in built in has nothing to open: reading again is all there is
          onClick: () => {
            if (openSignIn() === "none") retry();
          },
        }}
      >
        {SIGNED_OUT_LINE}
      </InlineStatus>
    );
  }
  return (
    <InlineStatus tone="error" role="alert" action={again}>
      {kind === "unreachable"
        ? UNREACHABLE_LINE
        : kind === "unavailable"
          ? UNAVAILABLE_LINE
          : error instanceof Error
            ? `This could not be read: ${error.message}`
            : "This could not be read."}
    </InlineStatus>
  );
}

export function NoAccess({ permission }: { permission: string }) {
  return (
    <InlineStatus role="status">
      {NO_ACCESS_LINE} It needs the permission <code>{permission}</code>.
    </InlineStatus>
  );
}
