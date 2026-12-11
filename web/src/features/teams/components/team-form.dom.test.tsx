// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { TeamsLimits } from "@/features/chat/hooks/use-ui-config";
import type { ApiAgent, ApiTeam, ApiTeamInput } from "@/lib/api/types";
import { blankTeam, type Failure, fieldsOf } from "../lib/editor";
import { type FormOutcome, TeamForm } from "./team-form";

/*
 * The form of a team preset: what the server refused is told at the field its `at` names, with the focus there, the field
 * marked and tied to the words; a stale save keeps what was typed and offers the current version.
 */
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

afterEach(cleanup);

const LIMITS: TeamsLimits = {
  limit: 50,
  minMembers: 2,
  maxMembers: 3,
  maxCharterBytes: 4096,
  minMaxHandoffs: 6,
  maxMaxHandoffs: 20,
  defaultMaxHandoffs: 6,
  minPushTokens: 4000,
  maxPushTokens: 100000,
  defaultPushTokens: 24000,
};
const agents = [
  { id: "chat", name: "Chat" },
  { id: "coder", name: "Coder" },
] as ApiAgent[];

const team: ApiTeam = {
  id: "t-abcdefghijkl",
  revision: "7",
  updatedAt: "2026-12-05T10:00:00Z",
  name: "crew",
  title: "Review crew",
  lead: "boss",
  members: [
    { name: "boss", target: { agentId: "chat" }, role: "" },
    { name: "coder", target: { agentId: "coder" }, role: "" },
  ],
  charter: "",
  maxHandoffs: 6,
  handoffApproval: "ask",
  pushTokens: 24000,
};

const refusal = (over: Partial<Failure> & Pick<Failure, "message" | "target">): Failure => ({
  reread: false,
  ...over,
});

function mount(
  outcome: FormOutcome,
  extra: Partial<{
    mode: "create" | "edit";
    initial: ReturnType<typeof blankTeam>;
    onLoadCurrent: () => Promise<string | null>;
  }> = {},
) {
  const onSubmit = vi.fn(async (_: ApiTeamInput) => outcome);
  render(
    <TeamForm
      heading="Edit “Review crew”"
      mode={extra.mode ?? "edit"}
      initial={extra.initial ?? fieldsOf(team)}
      limits={LIMITS}
      agents={agents}
      agentsNote={null}
      onSubmit={onSubmit}
      onCancel={() => {}}
      {...(extra.onLoadCurrent ? { onLoadCurrent: extra.onLoadCurrent } : {})}
    />,
  );
  return onSubmit;
}
const save = () => fireEvent.click(screen.getByRole("button", { name: /^Save/ }));

describe("TeamForm", () => {
  it("sends the preset as typed and, for a new team, follows the title with the name", async () => {
    const onSubmit = mount({ ok: true }, { mode: "create", initial: blankTeam(LIMITS) });
    fireEvent.change(screen.getByLabelText("Title"), { target: { value: "Review Crew" } });
    expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("review-crew");
    const [first, second] = screen.getAllByLabelText("Agent");
    if (!first || !second) throw new Error("no member");
    fireEvent.change(first, { target: { value: "chat" } });
    fireEvent.change(second, { target: { value: "chat" } });
    // the member's name follows its agent, and a second member of one agent is numbered
    expect(
      screen.getAllByLabelText("Name in the team").map((e) => (e as HTMLInputElement).value),
    ).toEqual(["chat", "chat-2"]);
    save();
    await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(1));
    expect(onSubmit.mock.calls[0]?.[0]).toMatchObject({
      name: "review-crew",
      title: "Review Crew",
      lead: "chat",
      maxHandoffs: 6,
      pushTokens: 24000,
      handoffApproval: "ask",
    });
  });

  it("adds a member up to the most, removes one down to the least, and keeps the lead a member", () => {
    mount({ ok: true });
    expect(screen.getByText("(2 of 3)")).toBeTruthy();
    for (const b of screen.getAllByRole("button", { name: /^Remove member/ })) {
      expect((b as HTMLButtonElement).disabled).toBe(true);
    }
    fireEvent.click(screen.getByRole("button", { name: "Add a member" }));
    expect(screen.getByText("(3 of 3)")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Add a member" })).toBeNull();
    expect(screen.getByText("A team has at most 3 members.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Remove member 1" }));
    expect(screen.getByText("(2 of 3)")).toBeTruthy();
    const lead = screen.getByLabelText("Lead") as HTMLSelectElement;
    expect(
      within(lead)
        .getAllByRole("option")
        .map((o) => o.textContent),
    ).toEqual(["coder", "Member 2"]);
  });

  it("says a number that is not a whole number at its field without sending", async () => {
    const onSubmit = mount({ ok: true });
    fireEvent.change(screen.getByLabelText("Most hand-offs for one message"), {
      target: { value: "many" },
    });
    save();
    const field = screen.getByLabelText("Most hand-offs for one message");
    await waitFor(() => expect(field.getAttribute("aria-invalid")).toBe("true"));
    expect(onSubmit).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(field);
  });

  it("shows the server's refusal beside the field it names, with the focus there", async () => {
    mount({
      ok: false,
      failure: refusal({
        message: "Member 2: you may not use this agent. Choose another one.",
        target: { field: "member", index: 1, part: "agentId" },
      }),
    });
    save();
    const second = screen.getAllByLabelText("Agent")[1] as HTMLElement;
    await waitFor(() => expect(second.getAttribute("aria-invalid")).toBe("true"));
    expect(document.activeElement).toBe(second);
    const words = screen.getByText(/Member 2: you may not use this agent/);
    expect(second.getAttribute("aria-describedby")).toBe(words.id);
    expect(screen.getAllByLabelText("Agent")[0]?.getAttribute("aria-invalid")).toBeNull();
  });

  it("puts a refusal of the name, the cap and the budget at those fields", async () => {
    for (const [field, label] of [
      ["name", "Name"],
      ["maxHandoffs", "Most hand-offs for one message"],
      ["pushTokens", "History budget for each turn, in tokens"],
      ["charter", "Charter (optional)"],
      ["lead", "Lead"],
    ] as const) {
      mount({ ok: false, failure: refusal({ message: `about ${field}`, target: { field } }) });
      save();
      const el = await screen.findByLabelText(label);
      await waitFor(() => expect(el.getAttribute("aria-invalid")).toBe("true"));
      expect(screen.getByText(`about ${field}`)).toBeTruthy();
      cleanup();
    }
  });

  it("shows the form's own refusal at the top, and a stale one offers the current version, keeping what was typed", async () => {
    const onLoadCurrent = vi.fn(async () => null);
    mount(
      {
        ok: false,
        failure: refusal({ message: "Changed elsewhere.", target: { field: "form" }, stale: true }),
      },
      { onLoadCurrent },
    );
    fireEvent.change(screen.getByLabelText("Title"), { target: { value: "Mine" } });
    save();
    expect((await screen.findByRole("alert")).textContent).toContain("Changed elsewhere.");
    expect((screen.getByLabelText("Title") as HTMLInputElement).value).toBe("Mine");
    fireEvent.click(screen.getByRole("button", { name: "Load the current version" }));
    await waitFor(() => expect(onLoadCurrent).toHaveBeenCalledTimes(1));
  });

  it("offers the wait only for the third approval, and a pause rule for each member", async () => {
    const onSubmit = mount({ ok: true });
    expect(screen.queryByLabelText(/Seconds to wait/)).toBeNull();
    fireEvent.click(screen.getByLabelText("Ask me, then go on after a wait"));
    fireEvent.change(screen.getByLabelText(/Seconds to wait/), { target: { value: "90" } });
    fireEvent.click(screen.getByLabelText("After coder finishes"));
    fireEvent.click(screen.getByLabelText("Before a pull request is opened"));
    save();
    await waitFor(() => expect(onSubmit).toHaveBeenCalled());
    expect(onSubmit.mock.calls[0]?.[0]).toMatchObject({
      handoffApproval: { after: { seconds: 90 } },
      checkpoints: { after: ["coder"], beforePullRequest: true },
    });
  });

  it("keeps an agent the list does not hold, so a team can be opened and saved as it is", () => {
    const initial = fieldsOf({
      ...team,
      members: [
        { name: "boss", target: { agentId: "gone-agent" }, role: "" },
        { name: "coder", target: { agentId: "coder" }, role: "" },
      ],
    });
    mount({ ok: true }, { initial });
    expect((screen.getAllByLabelText("Agent")[0] as HTMLSelectElement).value).toBe("gone-agent");
  });
});
