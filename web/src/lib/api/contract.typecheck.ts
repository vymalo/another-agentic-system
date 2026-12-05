/**
 * Contract drift guards. Compiled by `tsc --noEmit`, never imported.
 *
 * Each `@ts-expect-error` marks a deliberate mismatch with the CrateStack schemas of the orchestrator
 * (`orchestrator/schema/*.cstack`, ADR 0125), from which the clients in `generated/` are made at dev, build and test time.
 * It MUST be a type error. If a schema changes so that a line stops erroring, the unused directive fails the typecheck and
 * someone has to look at what the contract now allows.
 */

import { api, apiFrames, readerApi } from "./client";
import type { ThreadShareRequest } from "./generated/chat/src/models";
import type { Frame } from "./rpc";
import type { ApiMe, ApiPermission, ApiThread, ThreadState } from "./types";

// @ts-expect-error "running" is not a ThreadState
export const badState: ThreadState = "running";

// @ts-expect-error Thread requires lastSeq
export const badThread: ApiThread = {
  id: "x",
  title: "t",
  target: { agentId: "a" },
  state: "done",
  createdAt: "",
  updatedAt: "",
};

// @ts-expect-error Me requires the agents each agent permission is about
export const badMe: ApiMe = { user: "x", roles: [], permissions: [] };

// @ts-expect-error a permission's scope is own, and nothing else (ADR 0039)
export const badScope: ApiPermission = { permission: "thread.read", scope: "any" };

// @ts-expect-error `private` is not a way to share: stopping is `unshareThread` (ADR 0040)
export const badShare: ThreadShareRequest = { visibility: "private" };

export async function badCalls() {
  // @ts-expect-error a thread listing has no owner argument: it is the caller's own (ADR 0039)
  await api.listThreads({ owner: "*" });
  // @ts-expect-error unknown procedure
  await api.getThreads({});
  // @ts-expect-error a thread id is required
  await api.cancelThread({});
  // @ts-expect-error a stream is read with `apiFrames`, never called for one answer
  await api.runAgent({ agentId: "coder", body: {} });
  // @ts-expect-error `getSharedThread` is the signed-in reader's: the public one is `publicApi.getPublicSharedThread`
  await readerApi.getPublicSharedThread({ token: "t" });
}

/** The AG-UI operations: the streams are read by `apiFrames`, an item at a time. */
export async function frames() {
  const run: AsyncGenerator<Frame> = apiFrames("runAgent", {
    agentId: "coder",
    body: { threadId: "00000000-0000-7000-8000-000000000001", runId: "run-1", messages: [] },
  });
  // @ts-expect-error runAgent needs the agent it runs
  apiFrames("runAgent", { body: {} });
  // @ts-expect-error mode is `run` or absent
  apiFrames("connectThread", { threadId: "x", mode: "forever" });
  // @ts-expect-error the connect of a public link is `publicApi`'s, not the signed-in app's
  apiFrames("connectPublicSharedThread", { token: "t" });
  return run;
}
