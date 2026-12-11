import { describe, expect, it } from "vitest";
import { teamsOf } from "./use-ui-config";

const all = {
  limit: 50,
  minMembers: 2,
  maxMembers: 8,
  maxCharterBytes: 4096,
  minMaxHandoffs: 6,
  maxMaxHandoffs: 20,
  defaultMaxHandoffs: 6,
  minPushTokens: 4000,
  maxPushTokens: 100000,
  defaultPushTokens: 24000,
};

describe("teamsOf: `teams` of GET /api/config is the capability", () => {
  it("is nothing for no presets, a partial section, a zero, a fraction or a string", () => {
    expect(teamsOf(undefined)).toBeUndefined();
    expect(teamsOf(null)).toBeUndefined();
    expect(teamsOf({ ...all, limit: undefined })).toBeUndefined();
    expect(teamsOf({ ...all, maxMembers: 0 })).toBeUndefined();
    expect(teamsOf({ ...all, maxMembers: 8.5 })).toBeUndefined();
    expect(teamsOf({ ...all, maxMembers: "8" })).toBeUndefined();
  });

  it("is its ten numbers when all are whole and positive", () => {
    expect(teamsOf({ ...all, extra: "ignored" })).toEqual(all);
  });
});
