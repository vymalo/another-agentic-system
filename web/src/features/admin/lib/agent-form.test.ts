import { describe, expect, it } from "vitest";
import {
  agentFields as coderFields,
  agentUndrawn as coderUndrawn,
  flatten,
  unflatten,
} from "./agent-form";

const KEY = { secret: "s", key: "k" };
const FORM = {
  name: "builder",
  title: "Builder",
  model: { endpoint: "gateway", model: "m", wire: "chat", extraBody: { a: [1] } },
  sessions: { maxOpen: 4 },
  a2aPush: { allowedUrls: ["hooks.example.com"], giveUpAfterSecs: 60 },
  account: "person-1",
  environment: "large",
  agent: {
    kind: "coder",
    github: { appId: "i", privateKey: KEY, owners: ["o"] },
    languageServers: false,
    references: { from: "configMap", name: "refs", key: "refs.json" },
  },
};
const OFFERED = { endpoints: ["gateway"], classes: [] };

describe("the coder form as the page holds it", () => {
  it("comes back as it went", () => {
    expect(unflatten(flatten(FORM))).toStrictEqual(FORM);
  });

  it("reads `null` as absent", () => {
    const read = { ...FORM, image: null, agent: { ...FORM.agent, workers: null } };
    expect(unflatten(flatten(read))).toStrictEqual(FORM);
  });

  it("sends the references of one kind only, or none", () => {
    const flat = flatten(FORM);
    const secret = { ...flat, "agent.references.from": "secret", "agent.references.secret": KEY };
    expect((unflatten(secret).agent as { references: unknown }).references).toStrictEqual({
      from: "secret",
      secret: KEY,
    });
    const none = { ...flat, "agent.references.from": undefined };
    expect(unflatten(none).agent).not.toHaveProperty("references");
  });

  it("names what it does not draw, down to the values", () => {
    const fields = coderFields(flatten(FORM), OFFERED);
    expect(coderUndrawn(flatten(FORM), fields)).toStrictEqual([
      "model.wire",
      "model.extraBody.a",
      "account",
      "environment",
    ]);
  });

  it("draws no run pods box when the operator has none and none is set", () => {
    const keys = (classes: string[]) =>
      coderFields(flatten(FORM), { ...OFFERED, classes }).map((f) => f.key);
    expect(keys([])).not.toContain("agent.runPodSizeClass");
    expect(keys(["standard"])).toContain("agent.runPodSizeClass");
  });
});

describe("a variable list the page cannot take apart", () => {
  it("is never replaced by a variable beside it", () => {
    const env = [
      { name: "A", value: "1" },
      { name: "A", value: "2" },
    ];
    const flat = flatten({ agent: { kind: "a2a", image: "i:1", env } });
    const added = { ...flat, "agent.env[B]": { value: "3" } };
    expect((unflatten(added).agent as { env: unknown }).env).toStrictEqual(env);
  });
});
