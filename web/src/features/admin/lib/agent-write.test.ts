import { describe, expect, it, vi } from "vitest";
import { PlatformError } from "@/lib/platform/client";
import type { AgentDetail } from "@/lib/platform/types";
import { writeAgent } from "./agent-write";

const SEEN = {
  managedBy: "dashboard",
  deleting: false,
  representation: { form: { form: { name: "chat", title: "Chat" }, deployment: {} } },
} as unknown as AgentDetail;

const stale = () => new PlatformError("failed", 412, "read it again", { slug: "stale" });
/** A write that the API refuses `times` times as stale, then takes. */
const writer = (times: number) => {
  let left = times;
  return vi.fn(async (etag: string) => {
    if (left-- > 0) throw stale();
    return `written on ${etag}`;
  });
};
const reader = (etag: string | null, data: Partial<AgentDetail> = {}) =>
  vi.fn(async () => ({ data: { ...structuredClone(SEEN), ...data }, etag }));

describe("one write of an agent", () => {
  it("reads nothing when the first write is taken", async () => {
    const read = reader("b");
    expect(await writeAgent(writer(0), read, "a", SEEN)).toBe("written on a");
    expect(read).not.toHaveBeenCalled();
  });

  it("sends the same write again on the new tag when only the tag moved", async () => {
    const write = writer(2);
    expect(await writeAgent(write, reader("b"), "a", SEEN)).toBe("written on b");
    expect(write.mock.calls).toEqual([["a"], ["b"], ["b"]]);
  });

  it("gives up after three writes, with the stale answer", async () => {
    const write = writer(99);
    const read = reader("b");
    await expect(writeAgent(write, read, "a", SEEN)).rejects.toMatchObject({ slug: "stale" });
    expect(write).toHaveBeenCalledTimes(3);
    expect(read).toHaveBeenCalledTimes(2);
  });

  it.each([
    ["a member differs", reader("b", { managedBy: "gitops" })],
    ["the answer has no tag", reader(null)],
    ["the read fails", vi.fn(async () => Promise.reject(new Error("no")))],
  ])("writes once, and keeps the stale answer, when %s", async (_, read) => {
    const write = writer(99);
    await expect(writeAgent(write, read, "a", SEEN)).rejects.toMatchObject({ slug: "stale" });
    expect(write).toHaveBeenCalledTimes(1);
  });

  it("never writes again for a caller that says nothing of what was seen", async () => {
    const write = writer(99);
    const read = reader("b");
    await expect(writeAgent(write, read, "a", undefined)).rejects.toMatchObject({ slug: "stale" });
    expect([write.mock.calls.length, read.mock.calls.length]).toEqual([1, 0]);
  });

  it.each([
    ["a refusal that is not stale", new PlatformError("failed", 409, "no", { slug: "deleting" })],
    ["no answer", new PlatformError("unreachable", 0, "nothing")],
  ])("passes on %s without reading", async (_, error) => {
    const read = reader("b");
    const write = vi.fn(async () => Promise.reject(error));
    await expect(writeAgent(write, read, "a", SEEN)).rejects.toBe(error);
    expect(read).not.toHaveBeenCalled();
  });
});
