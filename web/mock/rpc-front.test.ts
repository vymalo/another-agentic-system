import { describe, expect, it } from "vitest";
import { problemOf } from "./rpc-client";
import { rpcError } from "./rpc-front";

describe("an RPC error of the mock", () => {
  it("carries the members of the problem other than its status and words as details", () => {
    const error = rpcError(400, {
      type: "about:blank",
      title: "Invalid request",
      status: 400,
      detail: "a bad blank",
      code: "bad_reference",
      at: "body",
      offset: 6,
    });
    expect(error).toEqual({
      code: "invalid_argument",
      message: "bad_reference: a bad blank",
      details: { at: "body", offset: 6 },
    });
    // read back, as the tests of the old routes read a problem
    expect(problemOf(400, error)).toMatchObject({
      status: 400,
      code: "bad_reference",
      detail: "a bad blank",
      at: "body",
      offset: 6,
    });
  });

  it("keeps the code in the details of a 401 and a 403, and has no details when there is nothing to carry", () => {
    expect(rpcError(403, { detail: "no", code: "no_access", rule: "r" }).details).toEqual({
      rule: "r",
      code: "no_access",
    });
    expect(rpcError(404, { detail: "gone", code: "not_found_thing" }).details).toBeUndefined();
  });
});
