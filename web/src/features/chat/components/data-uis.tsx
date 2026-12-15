"use client";

import { makeAssistantDataUI } from "@assistant-ui/react";
import {
  ACTIVITY,
  ACTOR_PART,
  activityPartName,
  PURPOSE_PART,
  parseError,
  parseLimit,
  parseStatus,
} from "@/features/chat/lib/agui/vymalo";
import { SessionCard } from "@/features/sessions/components/session-card";
import { CheckpointCardView } from "@/features/teams/components/checkpoint-card";
import { HandoffCardView } from "@/features/teams/components/handoff-card";
import { ACTIVITY_CHECKPOINT, ACTIVITY_HANDOFF } from "@/features/teams/lib/cards";
import { TrustedRequestCard } from "@/features/trusted/components/trusted-request";
import { ErrorCallout, FailedCallout } from "./parts/error-callout";
import { LimitNote } from "./parts/limit-note";
import { SurfaceActivity } from "./surface/surface-activity";

/*
 * The renderers of the activities that stand on their own in a turn (docs/api/agui.md, "vymalo.*
 * schemas"). `@assistant-ui/react-ag-ui` turns an `ACTIVITY_SNAPSHOT` of `activityType` into the
 * data part `agui-activity/<activityType>`; assistant-ui hands the part's `{ name, data }` to
 * `render`, and the thread renders it through `part.dataRendererUI`.
 *
 * The activities that are steps (a working status, an artifact, a check, a CI report, a rework, an
 * action, a step of steps/v1) are not drawn here, nor in the chat: the thread groups them and
 * draws nothing for the group, and the side panel's step tree (`lib/step-tree.ts`,
 * `steps/steps-pane.tsx`) is where they are. A shape a renderer does not know renders nothing.
 */

/** A status that reaches a leaf is a failure (lib/steps.ts keeps the others in the panel's tree). */
const StatusDataUI = makeAssistantDataUI<unknown>({
  name: activityPartName(ACTIVITY.status),
  render: ({ data }) => {
    const status = parseStatus(data);
    return status?.status === "failed" ? <FailedCallout data={status} /> : null;
  },
});

const ErrorDataUI = makeAssistantDataUI<unknown>({
  name: activityPartName(ACTIVITY.error),
  render: ({ data }) => {
    const error = parseError(data);
    return error ? <ErrorCallout data={error} /> : null;
  },
});

/** `vymalo.limit`: a limit deferred the run to the turn of its window, or stopped it mid-run. */
const LimitDataUI = makeAssistantDataUI<unknown>({
  name: activityPartName(ACTIVITY.limit),
  render: ({ data }) => {
    const limit = parseLimit(data);
    return limit ? <LimitNote data={limit} /> : null;
  },
});

/** The actor marker part is read by the message, not drawn. */
const ActorDataUI = makeAssistantDataUI<unknown>({
  name: ACTOR_PART,
  render: () => null,
});

/** The purpose marker (ADR 0031) is read by the turn, which keeps the answer and files the rest. */
const PurposeDataUI = makeAssistantDataUI<unknown>({
  name: PURPOSE_PART,
  render: () => null,
});

/**
 * `vymalo.job`: a message on a finished thread started the thread's next job (ADR 0020). The
 * message itself is the boundary a person sees, so the marker draws nothing.
 */
const JobDataUI = makeAssistantDataUI<unknown>({
  name: activityPartName(ACTIVITY.job),
  render: () => null,
});

/**
 * An A2UI surface (ADR 0013). `ThreadAgent` hands it over as this activity type, untouched, so
 * that it is validated (lib/a2ui/prepare.ts) before anything converts it.
 */
const SurfaceDataUI = makeAssistantDataUI<unknown>({
  name: activityPartName(ACTIVITY.surface),
  render: ({ data }) => <SurfaceActivity data={data} />,
});

/**
 * `vymalo.session`: the card of a subagent (child-sessions/v1). It is said again in runs of its own; it
 * draws only in its home run and nothing elsewhere. `vymalo.sessionStart` is the line above a turn
 * (`StartLine`, drawn by the turn), so it has no renderer here.
 */
const SessionDataUI = makeAssistantDataUI<unknown>({
  name: activityPartName(ACTIVITY.session),
  render: ({ data }) => <SessionCard data={data} />,
});

/**
 * `vymalo.trustedRequest`: an agent asked the client to draw a trusted component (ADR 0083,
 * `trusted-components/v1`). The card is the client's own — its mark, its words, its form and the
 * sentence that the agent cannot see what is typed — and an agent-drawn surface can never produce it,
 * because a trusted component is not a catalog component at all.
 */
const TrustedRequestDataUI = makeAssistantDataUI<unknown>({
  name: activityPartName(ACTIVITY.trustedRequest),
  render: ({ data }) => <TrustedRequestCard data={data} />,
});

/**
 * `vymalo.handoff` and `vymalo.checkpoint`: a team's member asked the person for a yes (ADR 0074). The cards are the web's
 * own, with its own buttons; what the member wrote is text. Said again at each change of state, a card is drawn in the run
 * that first said it (`ThreadAgent.foldTeamCard`) and reads its live state from the thread.
 */
const HandoffDataUI = makeAssistantDataUI<unknown>({
  name: activityPartName(ACTIVITY_HANDOFF),
  render: ({ data }) => <HandoffCardView data={data} />,
});

const CheckpointDataUI = makeAssistantDataUI<unknown>({
  name: activityPartName(ACTIVITY_CHECKPOINT),
  render: ({ data }) => <CheckpointCardView data={data} />,
});

/** Mounted once inside the runtime provider (chat-shell.tsx). */
export function DataUIs() {
  return (
    <>
      <StatusDataUI />
      <ErrorDataUI />
      <LimitDataUI />
      <ActorDataUI />
      <PurposeDataUI />
      <JobDataUI />
      <SurfaceDataUI />
      <SessionDataUI />
      <TrustedRequestDataUI />
      <HandoffDataUI />
      <CheckpointDataUI />
    </>
  );
}
