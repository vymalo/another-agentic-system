// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ApiTeamSummary } from "@/lib/api/types";
import { TeamPicker } from "./team-picker";

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

afterEach(cleanup);

const preset = (id: string, title: string): ApiTeamSummary => ({
  id,
  name: title.toLowerCase().replace(" ", "-"),
  title,
  lead: "lead",
  memberCount: 3,
  revision: "1",
  updatedAt: "2026-12-14T10:00:00Z",
});
const presets = [
  preset("t-aaaaaaaaaaaa", "Docs crew"),
  preset("t-bbbbbbbbbbbb", "Review <b>crew</b>"),
];

describe("the preset picker of a new chat", () => {
  it("draws nothing for a person with no preset", () => {
    const { container } = render(<TeamPicker presets={[]} chosen={null} onChange={() => {}} />);
    expect(container.innerHTML).toBe("");
  });

  it("says no team is chosen, and offers No team and each preset", async () => {
    render(<TeamPicker presets={presets} chosen={null} onChange={() => {}} />);
    const trigger = screen.getByRole("button", { name: "Team: none" });
    fireEvent.keyDown(trigger, { key: "Enter" });
    expect(await screen.findByRole("menuitemradio", { name: "No team" })).toBeTruthy();
    expect(screen.getByRole("menuitemradio", { name: /Docs crew/ })).toBeTruthy();
    // a title is the person's text
    expect(screen.getByRole("menuitemradio", { name: /Review <b>crew<\/b>/ })).toBeTruthy();
  });

  it("picks a preset by its id", async () => {
    const onChange = vi.fn();
    render(<TeamPicker presets={presets} chosen="t-aaaaaaaaaaaa" onChange={onChange} />);
    fireEvent.keyDown(screen.getByRole("button", { name: "Team: Docs crew" }), { key: "Enter" });
    fireEvent.click(await screen.findByRole("menuitemradio", { name: /Review/ }));
    expect(onChange).toHaveBeenCalledWith("t-bbbbbbbbbbbb");
  });

  it("gives no team for No team", async () => {
    const onChange = vi.fn();
    render(<TeamPicker presets={presets} chosen="t-aaaaaaaaaaaa" onChange={onChange} />);
    fireEvent.keyDown(screen.getByRole("button", { name: "Team: Docs crew" }), { key: "Enter" });
    fireEvent.click(await screen.findByRole("menuitemradio", { name: "No team" }));
    expect(onChange).toHaveBeenCalledWith(null);
  });

  it("falls back to no team for a chosen id the person no longer has", () => {
    render(<TeamPicker presets={presets} chosen="t-zzzzzzzzzzzz" onChange={() => {}} />);
    expect(screen.getByRole("button", { name: "Team: none" })).toBeTruthy();
  });
});
