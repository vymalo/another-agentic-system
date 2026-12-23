import { describe, expect, it } from "vitest";
import { createApiKey, newApiKeys } from "./apikeys";

const HELD = ["apikey.create", "thread.read"];
const body = { name: "CI", scopes: ["thread.read"], expiresInDays: 1 };

describe("the mock's API keys", () => {
  it("leaves the keys as they are when the store is down", () => {
    const keys = newApiKeys();
    keys.config.enabled = true;
    expect(createApiKey(keys, HELD, body, new Date("2027-01-01T00:00:00Z")).status).toBe(201);
    keys.config.down = true;
    // the key has expired by now: a store that cannot be written takes nothing away
    expect(createApiKey(keys, HELD, body, new Date("2027-02-01T00:00:00Z")).status).toBe(503);
    expect(keys.items).toHaveLength(1);
  });
});
