// @vitest-environment jsdom
import { act, cleanup, configure, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import type { ApiMe, ApiUserToolServer } from "@/lib/api/types";

/*
 * `McpCredential`, the one trusted component this build draws (ADR 0083, ADR 0046), through the real runtime and the
 * real transcript: a `vymalo.trustedRequest` activity draws the client's own card, the person fills it, and the agent
 * gets a **receipt** with no value of the secret. A component this build does not draw, and a person whose roles do not
 * let them add a server, get **words and a link** — never a form (decision 6).
 */
const client = vi.hoisted(() => ({
  GET: vi.fn(),
  POST: vi.fn(),
  PATCH: vi.fn(),
  DELETE: vi.fn(),
}));
vi.mock("@/lib/api/client", async () => ({
  ...(await vi.importActual<typeof import("@/lib/api/client")>("@/lib/api/client")),
  api: (await import("../../../../mock/rpc-legacy-api")).legacyApi(client),
}));

const person = vi.hoisted(() => ({ current: { status: "ready", me: null } as unknown }));
vi.mock("@/features/me/hooks/use-me", () => ({ useMe: () => person.current }));

import type { SurfaceHost } from "@/features/chat/components/surface/surface-host";
import { mountSurfaces, resetSeq, stubLayout } from "@/features/chat/components/surface/testing";
import { THREAD_ID } from "@/features/chat/lib/agui/testing";

configure({ asyncUtilTimeout: 10_000 });
beforeAll(stubLayout);
beforeEach(() => {
  resetSeq();
  client.GET.mockReset();
  client.POST.mockReset();
  client.PATCH.mockReset();
  person.current = { status: "ready", me: me() };
  client.GET.mockResolvedValue(listing());
});
afterEach(cleanup);

const SECRET = "tok-9f3a-this-is-a-secret-value";
const NEW_ID = "u-abcdefghij";

function me(permissions: string[] = ["thread.read", "thread.write", "tools.user.add"]): ApiMe {
  return {
    user: "tool-maker@example.com",
    roles: ["user", "tool-maker"],
    permissions: permissions.map((permission) => ({ permission })),
    agents: { read: ["plain"], invoke: ["plain"] },
  } as unknown as ApiMe;
}

const row = (over: Partial<ApiUserToolServer> = {}): ApiUserToolServer => ({
  id: NEW_ID,
  name: "My search",
  own: true,
  status: "ready",
  url: "https://mcp.example.com/mcp",
  auth: { kind: "bearer" },
  state: "connected",
  hasCredential: true,
  revision: "7",
  ...over,
});

const listing = (servers: ApiUserToolServer[] = []) => ({
  data: { servers, limit: 8, kinds: ["none", "bearer", "api_key", "oauth2"] },
  response: { status: 200, ok: true, headers: new Headers() },
});

const answer = (status: number, data: unknown) => ({
  data,
  response: { status, ok: true, headers: new Headers() },
});

const refused = (status: number, error: object) => ({
  error,
  response: { status, ok: false, headers: new Headers() },
});

const ACTOR = { "vymalo.actor": { type: "agent", name: "coder" } };

/** One run of a trusted request, and the thread left waiting for the person (so the form may act). */
function trustedRun(content: Record<string, unknown>, messageId = "trusted-3") {
  let seq = 0;
  const frame = (event: Record<string, unknown>, id?: number) => ({
    event,
    ...(id !== undefined ? { id } : {}),
  });
  return [
    frame({ type: "RUN_STARTED", threadId: THREAD_ID, runId: "run-1", protocolVersion: "1.0" }),
    frame(
      {
        type: "ACTIVITY_SNAPSHOT",
        messageId,
        activityType: "vymalo.trustedRequest",
        replace: false,
        content: { at: "2027-01-15T08:00:00Z", ...content },
        metadata: ACTOR,
      },
      ++seq,
    ),
    frame({
      type: "STATE_SNAPSHOT",
      snapshot: { thread: { state: "blocked", target: { agentId: "plain" }, title: "keys" } },
    }),
    frame(
      {
        type: "RUN_FINISHED",
        threadId: THREAD_ID,
        runId: "run-1",
        outcome: {
          type: "interrupt",
          interrupts: [{ id: "int-1", reason: "input_required", message: "Waiting" }],
        },
      },
      ++seq,
    ),
  ];
}

const CREDENTIAL = {
  component: "McpCredential",
  hints: { name: "My search", scopes: ["search.read", "search.write"], expiresInDays: 30 },
};

/** Mount the transcript, write one trusted request, and wait until the runtime has it. */
async function draw(
  content: Record<string, unknown> = CREDENTIAL,
  host: Partial<SurfaceHost> = {},
) {
  const send = vi.fn();
  const m = mountSurfaces({ send, ...host });
  const frames = trustedRun(content);
  await act(async () => {
    m.stream.frames(frames);
  });
  const last = frames.filter((f) => f.id !== undefined).at(-1)?.id;
  await waitFor(() => expect(m.agent.getSnapshot().lastSeq).toBe(last));
  return { ...m, send };
}

const card = () => screen.getByRole("region", { name: "Trusted request from coder" });

describe("a trusted request the client draws", () => {
  it("is the client's own card: the mark, the sentence, and the agent's hints prefilled", async () => {
    await draw();
    const region = card();
    expect(region.getAttribute("data-slot")).toBe("trusted-request");
    expect(region.textContent).toMatch(/The agent can’t see this/);
    // the hints, said as the agent's suggestions
    expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("My search");
    // the name and the scopes are the agent's suggestions, and the card says whose
    expect(screen.getAllByText(/Suggested by coder/)).toHaveLength(2);
    expect(screen.getByRole("list", { name: "Scopes" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Remove search.read" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Remove search.write" })).toBeTruthy();
    // the form is the client's, and nothing has been sent
    expect((screen.getByLabelText("Address") as HTMLInputElement).value).toBe("");
    expect(screen.getByLabelText("Token").getAttribute("type")).toBe("password");
    expect(client.POST).not.toHaveBeenCalled();
  });

  it("saves the key through the API and sends a receipt that holds no secret", async () => {
    client.POST.mockResolvedValue(answer(201, row()));
    const { send } = await draw();

    fireEvent.change(screen.getByLabelText("Address"), {
      target: { value: "https://mcp.example.com/mcp" },
    });
    fireEvent.change(screen.getByLabelText("Token"), { target: { value: SECRET } });
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Save" }));
    });

    await waitFor(() => expect(client.POST).toHaveBeenCalledTimes(1));
    const [path, options] = client.POST.mock.calls[0] ?? [];
    expect(path).toBe("/api/user-tool-servers");
    expect(options.body).toEqual({
      name: "My search",
      url: "https://mcp.example.com/mcp",
      auth: { kind: "bearer" },
      secret: SECRET,
    });

    await waitFor(() => expect(send).toHaveBeenCalledTimes(1));
    const action = send.mock.calls[0]?.[0] as Record<string, unknown>;
    // the card the person answered, and the receipt: nothing else reaches the agent
    expect(action).toEqual({
      name: "submit",
      surfaceId: "trusted-3",
      sourceComponentId: "McpCredential",
      context: {
        status: "created",
        id: NEW_ID,
        name: "My search",
        scopes: ["search.read", "search.write"],
      },
    });
    expect(JSON.stringify(action)).not.toContain(SECRET);
    // write-only: gone from the card, and in no part of the page
    expect(screen.queryByLabelText("Token")).toBeNull();
    expect(document.body.textContent).not.toContain(SECRET);
    expect(card().textContent).toContain("Saved: My search");
  });

  it("shows a refusal in the problem's words and sends no receipt", async () => {
    client.POST.mockResolvedValue(
      refused(400, { title: "Bad Request", detail: "the address was refused" }),
    );
    const { send } = await draw();

    fireEvent.change(screen.getByLabelText("Address"), {
      target: { value: "https://127.0.0.1/mcp" },
    });
    fireEvent.change(screen.getByLabelText("Token"), { target: { value: SECRET } });
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Save" }));
    });

    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).toContain("the address was refused"),
    );
    expect(send).not.toHaveBeenCalled();
    // the secret was cleared the moment it was sent: a refusal means typing it again
    expect((screen.getByLabelText("Token") as HTMLInputElement).value).toBe("");
    expect(document.body.textContent).not.toContain(SECRET);
  });

  it("re-keys one of the person's servers with the secret and its revision, and nothing else", async () => {
    client.GET.mockResolvedValue(
      listing([row({ id: "u-teamsearch", name: "Team search", revision: "4" })]),
    );
    client.PATCH.mockResolvedValue(
      answer(200, row({ id: "u-teamsearch", name: "Team search", revision: "5" })),
    );
    const { send } = await draw();

    await waitFor(() => expect(screen.getByLabelText("Server")).toBeTruthy());
    fireEvent.change(screen.getByLabelText("Server"), { target: { value: "u-teamsearch" } });
    // a re-key asks for the secret alone: no address, no name, no kind
    expect(screen.queryByLabelText("Address")).toBeNull();
    fireEvent.change(screen.getByLabelText("New token"), { target: { value: SECRET } });
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Save the key" }));
    });

    await waitFor(() => expect(client.PATCH).toHaveBeenCalledTimes(1));
    const [path, options] = client.PATCH.mock.calls[0] ?? [];
    expect(path).toBe("/api/user-tool-servers/{serverId}");
    expect(options.params).toEqual({ path: { serverId: "u-teamsearch" } });
    expect(options.body).toEqual({ secret: SECRET, revision: "4" });
    await waitFor(() => expect(send).toHaveBeenCalledTimes(1));
    const answered = send.mock.calls[0]?.[0] as { context: unknown } | undefined;
    expect(answered?.context).toEqual({
      status: "updated",
      id: "u-teamsearch",
      name: "Team search",
      scopes: ["search.read", "search.write"],
    });
  });
});

describe("a card this build cannot draw", () => {
  it("is words and a link, never a form", async () => {
    await draw({ component: "ModelServer", hints: {} });
    expect(card().textContent).toContain("ModelServer");
    expect(card().textContent).toMatch(/this version does not have/);
    const link = screen.getByRole("link", { name: "My tool servers" });
    expect(link.getAttribute("href")).toBe("/tools");
    expect(screen.queryByRole("form")).toBeNull();
    expect(document.querySelector('input[type="password"]')).toBeNull();
  });

  it("is words and a link for a person whose roles do not let them add a server", async () => {
    person.current = { status: "ready", me: me(["thread.read", "thread.write"]) };
    await draw();
    expect(card().textContent).toMatch(/Your roles do not let you add or change tool servers/);
    expect(screen.getByRole("link", { name: "My tool servers" }).getAttribute("href")).toBe(
      "/tools",
    );
    expect(screen.queryByRole("form")).toBeNull();
  });

  it("is words and a link where the deployment keeps no credentials", async () => {
    client.GET.mockResolvedValue({
      data: { servers: [], limit: 8, kinds: ["none"] },
      response: { status: 200, ok: true, headers: new Headers() },
    });
    await draw();
    await waitFor(() => expect(card().textContent).toMatch(/keeps no credentials/));
    expect(screen.queryByRole("form")).toBeNull();
  });
});

describe("ApiKeyCreate, the key the orchestrator makes", () => {
  const KEY = "ak_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaZ9x1";
  const MADE = {
    id: "0198c2d4-0000-7000-8000-000000000111",
    key: KEY,
    name: "CI pipeline",
    scopes: ["agent.read", "thread.read"],
    last4: "9x1".padStart(4, "Z"),
    createdAt: "2027-01-15T08:00:00Z",
    expiresAt: "2027-02-14T08:00:00Z",
  };
  const REQUEST = {
    component: "ApiKeyCreate",
    hints: {
      name: "CI pipeline",
      scopes: ["agent.read", "thread.read", "admin", "apikey.create"],
      expiresInDays: 400,
    },
  };

  beforeEach(() => {
    person.current = {
      status: "ready",
      me: me([
        "thread.read",
        "thread.write",
        "agent.read",
        "apikey.create",
        "account.delete",
        "tools.user.add",
      ]),
    };
  });

  it("draws the client's card, ticks only what the person holds and never a forbidden scope", async () => {
    await draw(REQUEST);
    expect(card().textContent).toMatch(/This app makes the key and shows it to you once/);
    expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("CI pipeline");
    // the person holds thread.read and agent.read (apikey.create, account.delete and tools.user.add are never offered; admin is not held)
    const boxes = screen.getAllByRole("checkbox") as HTMLInputElement[];
    expect(boxes.map((b) => b.id.split("-scope-")[1])).toEqual([
      "thread.read",
      "thread.write",
      "agent.read",
    ]);
    expect(boxes.filter((b) => b.checked).length).toBe(2);
    expect((screen.getByLabelText("Lasts") as HTMLSelectElement).value).toBe("90");
    expect(client.POST).not.toHaveBeenCalled();
  });

  it.each([
    [3, "3 days"],
    [1, "1 day"],
  ])(
    "offers and preselects a suggestion of %i days, shorter than every usual choice",
    async (hint, words) => {
      client.POST.mockResolvedValue(answer(201, MADE));
      await draw({ ...REQUEST, hints: { ...REQUEST.hints, expiresInDays: hint } });
      const lasts = screen.getByLabelText("Lasts") as HTMLSelectElement;
      expect(lasts.value).toBe(String(hint));
      expect([...lasts.options].map((o) => o.textContent)).toEqual([
        words,
        "7 days",
        "30 days",
        "90 days",
      ]);
      expect(card().textContent).toContain(`coder suggested ${words}. A key lasts at most 90.`);
      await act(async () => {
        fireEvent.click(screen.getByRole("button", { name: "Make the key" }));
      });
      await waitFor(() => expect(client.POST).toHaveBeenCalledTimes(1));
      expect(client.POST.mock.calls[0]?.[1].body.expiresInDays).toBe(hint);
    },
  );

  it("makes the key, shows it once, and the receipt that reaches the agent holds no key", async () => {
    client.POST.mockResolvedValue(answer(201, MADE));
    const { send } = await draw(REQUEST);
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Make the key" }));
    });
    await waitFor(() => expect(client.POST).toHaveBeenCalledTimes(1));
    const [path, options] = client.POST.mock.calls[0] ?? [];
    expect(path).toBe("/api/me/api-keys");
    expect(options.body).toEqual({
      name: "CI pipeline",
      scopes: ["agent.read", "thread.read"],
      expiresInDays: 90,
      roles: "snapshot",
    });

    // masked until revealed
    const shown = await screen.findByText(/•{12}/);
    expect(shown.textContent).not.toContain(KEY);
    fireEvent.click(screen.getByRole("button", { name: "Reveal for 20 seconds" }));
    expect(card().textContent).toContain(KEY);
    // nothing has reached the agent yet
    expect(send).not.toHaveBeenCalled();

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "I saved it" }));
    });
    expect(send).toHaveBeenCalledTimes(1);
    const action = send.mock.calls[0]?.[0] as Record<string, unknown>;
    expect(action).toEqual({
      name: "submit",
      surfaceId: "trusted-3",
      sourceComponentId: "ApiKeyCreate",
      context: {
        status: "created",
        id: MADE.id,
        name: "CI pipeline",
        scopes: ["agent.read", "thread.read"],
        last4: MADE.last4,
      },
    });
    expect(JSON.stringify(action)).not.toContain(KEY);
    // gone from the card, and from the page
    expect(document.body.textContent).not.toContain(KEY);
  });

  it("offers the two roles modes as labelled radios, snapshot first and chosen, and sends the one picked", async () => {
    client.POST.mockResolvedValue(answer(201, { ...MADE, rolesMode: "follow" }));
    await draw(REQUEST);
    const group = screen.getByRole("radiogroup", { name: "Which of your roles the key uses" });
    expect(group).toBeTruthy();
    const snapshot = screen.getByLabelText(/The roles you hold today/) as HTMLInputElement;
    const follow = screen.getByLabelText(
      /The roles you hold each time it is used/,
    ) as HTMLInputElement;
    expect(snapshot.checked).toBe(true);
    expect(follow.checked).toBe(false);
    // each choice says what it means, and the input points at those words
    expect(snapshot.getAttribute("aria-describedby")).toBeTruthy();
    expect(
      document.getElementById(follow.getAttribute("aria-describedby") ?? "")?.textContent,
    ).toMatch(/loses it too/);
    fireEvent.click(follow);
    expect(follow.checked).toBe(true);
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Make the key" }));
    });
    await waitFor(() => expect(client.POST).toHaveBeenCalledTimes(1));
    expect(client.POST.mock.calls[0]?.[1].body.roles).toBe("follow");
    expect((await screen.findByText(/Follows your roles/)).getAttribute("data-slot")).toBe(
      "api-key-mode",
    );
  });

  it("says in plain words that this deployment cannot follow roles", async () => {
    client.POST.mockResolvedValue(
      refused(422, {
        title: "Unprocessable",
        detail: "no roles claim",
        code: "follow_roles_unavailable",
      }),
    );
    await draw(REQUEST);
    fireEvent.click(screen.getByLabelText(/The roles you hold each time it is used/));
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Make the key" }));
    });
    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).toContain("cannot follow your roles"),
    );
  });

  it("names the limit of a followed maker's roles when the orchestrator serves it, and links to the keys page", async () => {
    client.GET.mockResolvedValue(answer(200, { keys: [], followRolesMaxAgeHours: 48 }));
    await draw(REQUEST);
    await waitFor(() =>
      expect(card().textContent).toContain("has not seen you signed in for 2 days"),
    );
    const link = screen.getByRole("link", { name: "My API keys" });
    expect(link.getAttribute("href")).toBe("/keys");
  });

  it("does not name a number the orchestrator did not serve", async () => {
    client.GET.mockResolvedValue(answer(200, { keys: [] }));
    await draw(REQUEST);
    await waitFor(() => expect(card().textContent).toContain("signed in for a while"));
  });

  it("shows a refusal in the problem's words and makes no receipt", async () => {
    client.POST.mockResolvedValue(
      refused(409, {
        title: "Conflict",
        detail: "a person has at most 10 API keys that are still good",
      }),
    );
    const { send } = await draw(REQUEST);
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Make the key" }));
    });
    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).toContain("at most 10 API keys"),
    );
    expect(send).not.toHaveBeenCalled();
  });

  it("is words alone, with no link and no form, for a person whose roles do not let them make keys", async () => {
    person.current = { status: "ready", me: me(["thread.read", "thread.write"]) };
    await draw(REQUEST);
    expect(card().textContent).toMatch(/Your roles do not let you make API keys/);
    expect(screen.queryByRole("link")).toBeNull();
    expect(screen.queryByRole("form")).toBeNull();
  });
});
