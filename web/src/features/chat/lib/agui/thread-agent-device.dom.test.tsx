// @vitest-environment jsdom
import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { LiveStream, sse } from "./testing";
import { mountRuntime } from "./testing-runtime";

afterEach(cleanup);

/*
 * Presence (ADR 0077, docs/api/notifications-v1.md): the owner's connect stream carries the id of this device as
 * `X-Vymalo-Device`, so a thread this device shows sends it no push. A browser that never registered sends none.
 */
describe("the device id on the connect stream", () => {
  it("sends the registered device as X-Vymalo-Device", async () => {
    const connect = new LiveStream();
    const { agent, calls } = mountRuntime(() => sse(connect.body), { deviceId: () => "dev-1" });
    agent.start();
    await waitFor(() => expect(calls.map((c) => c.deviceId)).toEqual(["dev-1"]));
    agent.stop();
  });

  it("sends no header when the browser has no device", async () => {
    const connect = new LiveStream();
    const { agent, calls } = mountRuntime(() => sse(connect.body));
    agent.start();
    await waitFor(() => expect(calls).toHaveLength(1));
    expect(calls[0]?.deviceId).toBeUndefined();
    agent.stop();
  });
});
