import { describe, expect, it } from "vitest";
import { completeGithubLink, configure, listMyLinks, newLinks, startGithubLink } from "./links";

const NOW = "2026-12-03T12:00:00.000Z";

describe("the mock's links clock", () => {
  it("makes a link at the time a test pinned, so a screen has no date that moves", () => {
    const links = newLinks();
    expect(configure(links, { now: NOW, link: {} })).toBeNull();
    expect(listMyLinks(links).body).toMatchObject({ github: { state: "linked", linkedAt: NOW } });
  });

  it("completes a flow at the pinned time", () => {
    const links = newLinks();
    configure(links, { now: NOW });
    const started = startGithubLink(
      links,
      true,
      { redirectUri: "http://127.0.0.1:3000/links" },
      "http://127.0.0.1:4010",
      Date.now(),
    );
    const state = new URL((started.body as { authorizeUrl: string }).authorizeUrl).searchParams.get(
      "state",
    );
    const done = completeGithubLink(links, { code: "any", state }, Date.now());
    expect(done.body).toMatchObject({ login: "octocat", linkedAt: NOW });
  });

  it("lists the web's own page as a redirect address", () => {
    const links = newLinks();
    const started = startGithubLink(
      links,
      true,
      { redirectUri: "https://chat.example.test/links" },
      "http://127.0.0.1:4010",
      Date.now(),
    );
    expect(started.status).toBe(200);
  });

  it("refuses a `now` that is not an instant", () => {
    expect(configure(newLinks(), { now: "yesterday" })).toMatch(/ISO 8601/);
  });
});
