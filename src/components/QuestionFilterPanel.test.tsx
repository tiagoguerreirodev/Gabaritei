import { render, screen } from "@solidjs/testing-library";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import { tree } from "../pages/bank/bankFixtures";
import { emptyBancoState } from "../pages/bank/filterUrl";
import QuestionFilterPanel from "./QuestionFilterPanel";

describe("QuestionFilterPanel", () => {
  it("renders_without_counts_and_reports_changes", async () => {
    mockIPC(() => []);
    const onChange = vi.fn();
    render(() => <QuestionFilterPanel tree={tree} state={emptyBancoState} onChange={onChange} />);

    const wrong = screen.getByRole("button", { name: /Erradas/ });
    expect(wrong).toHaveTextContent(/^Erradas$/);

    await userEvent.click(wrong);

    expect(onChange).toHaveBeenCalledWith({
      ...emptyBancoState,
      filter: { ...emptyBancoState.filter, statuses: ["wrong"] },
    });
  });
});
