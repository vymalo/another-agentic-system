// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ThreadViewProvider } from "@/features/chat/components/thread-view";
import type { CheckpointCard } from "../lib/cards";

const api = vi.hoisted(() => ({ decideHandoff: vi.fn(), decideCheckpoint: vi.fn() }));
vi.mock("@/lib/api/client", async () => ({
  ...(await vi.importActual<typeof import("@/lib/api/client")>("@/lib/api/client")),
  api,
}));

import { CheckpointCardView } from "./checkpoint-card";

const THREAD = "22222222-2222-4222-8222-222222222222";
const content = (over: Record<string, unknown> = {}) => ({
  checkpoint: 2,
  member: "reviewer",
  reason: "the schema changed; <i>look</i> before I go on",
  state: "pending",
  at: "2026-12-14T10:00:00Z",
  card: "checkpoint-2",
  home: true,
  ...over,
});

function view(data: unknown, live?: CheckpointCard, mayAnswer = true) {
  return render(
    <ThreadViewProvider
      value={{
        state: "blocked",
        waiting: true,
        agentId: "adam",
        threadId: THREAD,
        mayAnswer,
        ...(live ? { checkpoints: new Map([["checkpoint-2", live]]) } : {}),
      }}
    >
      <CheckpointCardView data={data} />
    </ThreadViewProvider>,
  );
}

beforeEach(() => {
  api.decideCheckpoint
    .mockReset()
    .mockResolvedValue({ response: { ok: true, status: 200 }, data: {} });
});
afterEach(cleanup);

describe("the checkpoint card", () => {
  it("names the member and shows the reason as text, never as markup", () => {
    const { container } = view(content());
    expect(screen.getByRole("article", { name: /@reviewer asked for a checkpoint/ })).toBeTruthy();
    expect(container.querySelector('[data-slot="checkpoint-reason"]')?.textContent).toBe(
      "the schema changed; <i>look</i> before I go on",
    );
    expect(container.querySelector("i")).toBeNull();
  });

  it("continues through decideCheckpoint with the number of the card, and nothing else", async () => {
    view(content());
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    await waitFor(() =>
      expect(api.decideCheckpoint).toHaveBeenCalledWith({
        threadId: THREAD,
        checkpoint: 2,
        body: { decision: "continue" },
      }),
    );
    expect(api.decideHandoff).not.toHaveBeenCalled();
  });

  it("says in words why a continue was refused", async () => {
    api.decideCheckpoint.mockResolvedValue({
      response: { ok: false, status: 409 },
      error: { status: 409, code: "no_pending_checkpoint" },
    });
    view(content());
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect((await screen.findByRole("alert")).textContent).toMatch(/already answered/);
  });

  it("says how an answered checkpoint ended, with no button", () => {
    const live = {
      checkpoint: 2,
      member: "reviewer",
      reason: "",
      state: "continued",
    } as CheckpointCard;
    const { container } = view(content(), live);
    expect(container.querySelector('[data-slot="checkpoint-outcome"]')?.textContent).toMatch(
      /You continued/,
    );
    expect(screen.queryByRole("button", { name: "Continue" })).toBeNull();
  });

  it("says a later hand-off or message ended it", () => {
    const { container } = view(content({ state: "superseded" }));
    expect(container.querySelector('[data-slot="checkpoint-outcome"]')?.textContent).toMatch(
      /ended/,
    );
  });

  it("is inert for a reader of a shared thread", () => {
    const { container } = view(content(), undefined, false);
    expect(screen.queryByRole("button", { name: "Continue" })).toBeNull();
    expect(container.querySelector('[data-slot="checkpoint-inert"]')).not.toBeNull();
  });

  it("draws nothing outside its home run", () => {
    expect(view(content({ home: false })).container.innerHTML).toBe("");
  });
});
