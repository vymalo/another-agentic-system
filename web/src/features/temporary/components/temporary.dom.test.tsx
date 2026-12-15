// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { isTemporary } from "../lib/temporary";
import { TemporaryChip, TemporaryMark } from "./temporary-mark";
import { TemporaryNotice, TemporaryToggle } from "./temporary-toggle";

afterEach(cleanup);

describe("the switch of a new chat", () => {
  it("is a toggle button that says its state and turns it over", () => {
    const onChange = vi.fn();
    const { rerender } = render(<TemporaryToggle on={false} onChange={onChange} />);
    const button = screen.getByRole("button", { name: "Temporary chat" });
    expect(button.getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(button);
    expect(onChange).toHaveBeenLastCalledWith(true);
    rerender(<TemporaryToggle on onChange={onChange} />);
    expect(
      screen.getByRole("button", { name: "Temporary chat" }).getAttribute("aria-pressed"),
    ).toBe("true");
    fireEvent.click(screen.getByRole("button", { name: "Temporary chat" }));
    expect(onChange).toHaveBeenLastCalledWith(false);
  });

  it("has a notice that says what it does, in words", () => {
    render(<TemporaryNotice />);
    const notice = screen.getByRole("status");
    expect(notice.textContent).toContain("24 hours");
    expect(notice.textContent).toContain("usage is kept");
    expect(notice.textContent).toContain("memory stays off");
  });
});

describe("the marks of a temporary thread", () => {
  it("the row's mark and the header's chip say it in words, not by shape alone", () => {
    render(
      <>
        <TemporaryMark />
        <TemporaryChip />
      </>,
    );
    expect(document.querySelector('[data-slot="temporary-mark"]')?.textContent).toContain(
      "temporary chat",
    );
    expect(document.querySelector('[data-slot="temporary-chip"]')?.textContent).toBe(
      "Temporary chat",
    );
  });

  it("a thread is temporary only when the API says true", () => {
    expect(isTemporary({ temporary: true })).toBe(true);
    expect(isTemporary({})).toBe(false);
    expect(isTemporary({ temporary: false })).toBe(false);
    expect(isTemporary(null)).toBe(false);
  });
});
