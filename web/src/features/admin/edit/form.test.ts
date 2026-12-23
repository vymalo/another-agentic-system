import { describe, expect, it } from "vitest";
import { PlatformError } from "@/lib/platform/client";
import { sharedKind } from "../lib/kinds";
import { merge, namesSecret, refusalOf, same, say, toSend } from "./form";

const fields = sharedKind("models")?.edit?.fields ?? [];

describe("merging after a conflict", () => {
  const base = { title: "A", models: ["x"], baseUrl: { value: "https://a.example" }, extra: 1 };

  it("keeps what the person typed, takes what they did not touch, and names what both changed", () => {
    const mine = { ...base, title: "Mine" };
    const theirs = { ...base, title: "Theirs", models: ["x", "y"], extra: 2 };
    expect(merge(base, mine, theirs)).toEqual({
      draft: { ...theirs, title: "Mine" },
      conflicts: ["title"],
      taken: ["models", "extra"],
    });
  });

  it("is no conflict when both said the same", () => {
    const mine = { ...base, title: "B" };
    expect(merge(base, mine, { ...mine }).conflicts).toEqual([]);
  });

  it("keeps a member the person took out, and one only they added", () => {
    const withKey = { ...base, apiKey: { secret: "s", key: "k" } };
    const { apiKey, ...mine } = withKey;
    expect(merge(withKey, mine, { ...withKey, note: "n" }).draft).toEqual({ ...base, note: "n" });
  });

  it("compares members in any order", () => {
    expect(same({ a: 1, b: [{ c: 2 }] }, { b: [{ c: 2 }], a: 1 })).toBe(true);
    expect(same({ a: [1, 2] }, { a: [2, 1] })).toBe(false);
  });
});

describe("what a form says", () => {
  it("knows when saving it needs the permission to pick Secrets", () => {
    expect(namesSecret(fields, { baseUrl: { value: "https://a.example" } })).toBe(false);
    expect(namesSecret(fields, { apiKey: { secret: "s", key: "k" } })).toBe(true);
    expect(namesSecret(fields, { baseUrl: { secret: { secret: "s", key: "k" } } })).toBe(true);
  });

  it("draws an address in a conflict without what could be a credential", () => {
    const address = fields.find((f) => f.key === "baseUrl");
    expect(say(address, { value: "https://u:pw@a.example/v1" })).not.toContain("pw");
  });

  it("never says an image address that could hold a credential", () => {
    const image = sharedKind("environments")?.edit?.fields.find((f) => f.key === "image");
    expect(say(image, { ref: "bot:pw@registry.example/a:1" })).toBe("(hidden)");
    expect(say(image, { ref: `r.example/a@sha256:${"a".repeat(64)}` })).toContain("@sha256:");
  });

  it("leaves the blank lines of a changed list out, and an unchanged one as it was", () => {
    expect(toSend(fields, { models: [] }, { models: ["a", "", " b "] })).toEqual({
      models: ["a", "b"],
    });
    expect(toSend(fields, { models: [""] }, { models: [""] })).toEqual({ models: [""] });
  });
});

describe("a refusal", () => {
  it("puts each message at its field, and the rest in the summary", () => {
    const error = new PlatformError("failed", 422, "3 fields are not valid", {
      errors: [
        { field: "baseUrl.value", message: "is not a URL" },
        { field: "models[1]", message: "name an alias" },
        { field: "reasoning[x]", message: "at most 7 levels" },
      ],
    });
    const refusal = refusalOf(
      error,
      fields.map((f) => f.key),
    );
    expect(refusal.fields).toEqual({
      baseUrl: ["baseUrl.value: is not a URL"],
      models: ["models[1]: name an alias"],
    });
    expect(refusal.rest).toEqual(["reasoning[x]: at most 7 levels"]);
  });

  it("is unsure unless the answer surely refused", () => {
    const unsure = (status: number, slug?: string) =>
      refusalOf(new PlatformError("failed", status, "d", slug ? { slug } : {}), []).unsure;
    expect([403, 409, 422].map((s) => unsure(s))).toEqual([false, false, false]);
    expect(unsure(503, "unavailable")).toBe(false);
    expect([unsure(0), unsure(200), unsure(502), unsure(503)]).toEqual([true, true, true, true]);
  });

  it.each([
    [
      new PlatformError("forbidden", 403, "d", { permission: "platform:models.write" }),
      "models.write",
    ],
    [new PlatformError("unauthorized", 401, "d"), "sign-in"],
    [new PlatformError("unavailable", 503, "d"), "cannot answer"],
    [new PlatformError("unreachable", 0, "d"), "cannot be reached"],
    [
      new PlatformError("failed", 409, "model x is being deleted", { slug: "deleting" }),
      "being deleted",
    ],
    [new PlatformError("failed", 404, "d", { slug: "not-found" }), "was deleted"],
  ])("says %s", (error, words) => {
    expect(refusalOf(error, []).line).toContain(words);
  });
});
