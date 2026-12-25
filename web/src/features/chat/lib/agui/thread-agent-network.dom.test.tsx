// @vitest-environment jsdom
import { act, cleanup, configure, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import type { NetworkTier } from "@/features/network/lib/network-tier";
import { SentTiers } from "@/features/tier/lib/sent";
import { LiveStream, problem, sse } from "./testing";
import { mountRuntime } from "./testing-runtime";

configure({ asyncUtilTimeout: 10_000 });
afterEach(cleanup);

type Body = {
  runId: string;
  messages: { id: string; content: string }[];
  forwardedProps: Record<string, unknown>;
};

const started = (runId: string) => ({
  event: { type: "RUN_STARTED", threadId: "t", runId, protocolVersion: "1.0" },
});

/** An orchestrator that accepts every run. */
const accepting = (connect: LiveStream) => (call: { method: string; body?: unknown }) => {
  if (call.method === "GET") return sse(connect.body);
  const post = new LiveStream();
  post.frames([started((call.body as Body).runId)]);
  return sse(post.body);
};

describe("the network tier on the runs ThreadAgent posts (ADR 0062)", () => {
  it("posts the person's pick as forwardedProps[vymalo.networkTier] with the message, and tells the sink under the message's id", async () => {
    const tiers = new SentTiers<NetworkTier>();
    const connect = new LiveStream();
    const { agent, calls, runtime } = mountRuntime(accepting(connect), {
      networkTiers: tiers,
      target: () => ({ agentId: "plain", release: null, networkTier: "offline" as NetworkTier }),
    });
    agent.start();
    await act(async () => {
      await runtime().thread.append("look around");
    });
    const body = calls.find((c) => c.method === "POST")?.body as Body;
    expect(body.forwardedProps["vymalo.networkTier"]).toBe("offline");
    // the badge is the bubble's, which holds the runtime's message; the id the message went out under is
    // the draft's (ADR 0082, C4), so the two are not the same
    const mine = runtime()
      .thread.getState()
      .messages.find((m) => m.role === "user");
    expect(mine?.id).toBeDefined();
    expect(mine?.id).not.toBe(body.messages[0]?.id);
    expect(tiers.of(mine?.id ?? "")).toBe("offline");
    agent.stop();
  });

  it("sends no member when the person picked nothing: the agent works under its default", async () => {
    const tiers = new SentTiers<NetworkTier>();
    const connect = new LiveStream();
    const { agent, calls, runtime } = mountRuntime(accepting(connect), { networkTiers: tiers });
    agent.start();
    await act(async () => {
      await runtime().thread.append("plain words");
    });
    const body = calls.find((c) => c.method === "POST")?.body as Body;
    expect(body.forwardedProps).not.toHaveProperty("vymalo.networkTier");
    expect(tiers.of(body.messages[0]?.id ?? "")).toBeUndefined();
    agent.stop();
  });

  it("reads the pick at each send: a later message goes under the pick it was sent with", async () => {
    let networkTier: NetworkTier | undefined = "allow-list";
    const connect = new LiveStream();
    const { agent, calls, runtime } = mountRuntime(accepting(connect), {
      target: () => ({ agentId: "plain", release: null, networkTier }),
    });
    agent.start();
    await act(async () => {
      await runtime().thread.append("first");
    });
    networkTier = "open";
    await act(async () => {
      await runtime().thread.append("second");
    });
    const posts = calls.filter((c) => c.method === "POST").map((c) => c.body as Body);
    expect(posts.map((b) => b.forwardedProps["vymalo.networkTier"])).toEqual([
      "allow-list",
      "open",
    ]);
    agent.stop();
  });

  it("sendWhileWorking posts it too, beside vymalo.send", async () => {
    const connect = new LiveStream();
    const { agent, calls } = mountRuntime(accepting(connect), {
      target: () => ({ agentId: "plain", release: null, networkTier: "open" as NetworkTier }),
    });
    agent.start();
    await act(async () => {
      await agent.sendWhileWorking("redo it", "steer");
    });
    const body = calls.find((c) => c.method === "POST")?.body as Body;
    expect(body.forwardedProps["vymalo.send"]).toBe("steer");
    expect(body.forwardedProps["vymalo.networkTier"]).toBe("open");
    agent.stop();
  });

  it("forgets the tier of a send the orchestrator refused (422): the message is not in the transcript", async () => {
    const tiers = new SentTiers<NetworkTier>();
    const connect = new LiveStream();
    const { agent, calls, runtime } = mountRuntime(
      (call) =>
        call.method === "GET"
          ? sse(connect.body)
          : problem(422, "Unprocessable", "this agent does not take the network tier 'open'"),
      {
        networkTiers: tiers,
        target: () => ({ agentId: "plain", release: null, networkTier: "open" as NetworkTier }),
      },
    );
    agent.start();
    await act(async () => {
      void runtime().thread.append("go wild");
    });
    await waitFor(() => expect(calls.some((c) => c.method === "POST")).toBe(true));
    const body = calls.find((c) => c.method === "POST")?.body as Body;
    expect(body.forwardedProps["vymalo.networkTier"]).toBe("open");
    await waitFor(() => expect(tiers.of(body.messages[0]?.id ?? "")).toBeUndefined());
    agent.stop();
  });

  it("reads the tier a message carried from the log (a reload, another tab) onto the transcript's message", async () => {
    const connect = new LiveStream();
    const { agent, runtime, messages } = mountRuntime(() => sse(connect.body));
    agent.start();
    await act(async () => {
      connect.frames([
        { event: { type: "RUN_STARTED", threadId: "t", runId: "r1", protocolVersion: "1.0" } },
        {
          event: {
            type: "TEXT_MESSAGE_START",
            messageId: "m-1",
            role: "user",
            metadata: { "vymalo.networkTier": "open" },
          },
        },
        { event: { type: "TEXT_MESSAGE_CONTENT", messageId: "m-1", delta: "go" } },
        { id: 1, event: { type: "TEXT_MESSAGE_END", messageId: "m-1" } },
      ]);
    });
    await waitFor(() => expect(messages().some((m) => m.role === "user")).toBe(true));
    const user = runtime()
      .thread.getState()
      .messages.find((m) => m.role === "user");
    expect(user?.metadata.custom.networkTier).toBe("open");
    agent.stop();
  });

  it("ignores a tier in the log that is not one of the three words", async () => {
    const connect = new LiveStream();
    const { agent, runtime, messages } = mountRuntime(() => sse(connect.body));
    agent.start();
    await act(async () => {
      connect.frames([
        { event: { type: "RUN_STARTED", threadId: "t", runId: "r1", protocolVersion: "1.0" } },
        {
          event: {
            type: "TEXT_MESSAGE_START",
            messageId: "m-1",
            role: "user",
            metadata: { "vymalo.networkTier": "root" },
          },
        },
        { event: { type: "TEXT_MESSAGE_CONTENT", messageId: "m-1", delta: "go" } },
        { id: 1, event: { type: "TEXT_MESSAGE_END", messageId: "m-1" } },
      ]);
    });
    await waitFor(() => expect(messages().some((m) => m.role === "user")).toBe(true));
    const user = runtime()
      .thread.getState()
      .messages.find((m) => m.role === "user");
    expect(user?.metadata.custom).not.toHaveProperty("networkTier");
    agent.stop();
  });
});
