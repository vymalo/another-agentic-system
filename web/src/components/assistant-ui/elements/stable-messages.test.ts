import { describe, expect, it } from "vitest";
import { type Keyed, stableKeys } from "./stable-messages";

const NONE: Keyed = { ids: [], keys: [] };

describe("the keys of the messages", () => {
  it("keeps the key of the running turn when the log names it", () => {
    const running = stableKeys(NONE, ["u1", "__optimistic__a"]);
    expect(stableKeys(running, ["u1", "a1"]).keys).toEqual(["u1", "__optimistic__a"]);
    expect(stableKeys(stableKeys(running, ["u1", "a1"]), ["u1", "a1"]).keys).toEqual(running.keys);
  });

  it("keeps it when the next message of the run starts in the same change", () => {
    const running = stableKeys(NONE, ["u1", "__optimistic__a"]);
    expect(stableKeys(running, ["u1", "a1", "__optimistic__b"]).keys).toEqual([
      "u1",
      "__optimistic__a",
      "__optimistic__b",
    ]);
  });

  it("gives any other change of a place a key of its own", () => {
    const shown = stableKeys(NONE, ["u1", "a1"]);
    // another branch of the conversation, not a rename
    expect(stableKeys(shown, ["u2", "a2"]).keys).toEqual(["u2", "a2"]);
    // earlier turns come in above: a message keeps its own key wherever it moved
    const running = stableKeys(NONE, ["__optimistic__a"]);
    expect(stableKeys(running, ["u0", "__optimistic__a"]).keys).toEqual(["u0", "__optimistic__a"]);
  });
});
