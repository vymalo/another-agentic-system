// @vitest-environment jsdom
import { act, cleanup, configure } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { LiveStream, sse } from "./testing";
import { mountRuntime } from "./testing-runtime";

configure({ asyncUtilTimeout: 10_000 });
afterEach(cleanup);

type Body = { runId: string; forwardedProps: Record<string, unknown> };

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

describe("a temporary chat on the run ThreadAgent posts (docs/api/temporary-chat-v1.md)", () => {
  it("posts forwardedProps[vymalo.temporary] = true when the target says the chat is temporary", async () => {
    const connect = new LiveStream();
    const { agent, calls, runtime } = mountRuntime(accepting(connect), {
      target: () => ({ agentId: "plain", release: null, temporary: true }),
    });
    agent.start();
    await act(async () => {
      await runtime().thread.append("a secret");
    });
    const body = calls.find((c) => c.method === "POST")?.body as Body;
    expect(body.forwardedProps["vymalo.temporary"]).toBe(true);
    agent.stop();
  });

  it("sends no member for an ordinary chat, or when the target says false", async () => {
    for (const temporary of [undefined, false]) {
      const connect = new LiveStream();
      const { agent, calls, runtime } = mountRuntime(accepting(connect), {
        target: () => ({ agentId: "plain", release: null, temporary }),
      });
      agent.start();
      await act(async () => {
        await runtime().thread.append("plain words");
      });
      const body = calls.find((c) => c.method === "POST")?.body as Body;
      expect(body.forwardedProps).not.toHaveProperty("vymalo.temporary");
      agent.stop();
    }
  });
});
