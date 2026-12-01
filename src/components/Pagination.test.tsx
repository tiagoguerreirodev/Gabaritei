import { render, screen } from "@solidjs/testing-library";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import Pagination, { pageWindow } from "./Pagination";

const renderPagination = (page: number, pages: number, onPage = vi.fn()) => {
  render(() => <Pagination page={page} pages={pages} onPage={onPage} />);
  return onPage;
};
const ellipses = () => document.querySelectorAll(".pagination-ellipsis").length;
const numbers = () =>
  screen
    .getAllByRole("button")
    .map((button) => button.textContent)
    .filter((text) => /^\d+$/.test(text));

describe("pageWindow", () => {
  it("lists_five_consecutive_pages_around_the_current_one", () => {
    expect(pageWindow(6, 12)).toEqual([4, 5, 6, 7, 8]);
  });

  it("sticks_to_the_start_and_the_end", () => {
    expect(pageWindow(1, 12)).toEqual([1, 2, 3, 4, 5]);
    expect(pageWindow(12, 12)).toEqual([8, 9, 10, 11, 12]);
  });

  it("lists_every_page_when_there_are_fewer_than_five", () => {
    expect(pageWindow(2, 3)).toEqual([1, 2, 3]);
  });
});

describe("Pagination", () => {
  it("shows_an_ellipsis_only_after_the_window_on_the_first_page", () => {
    renderPagination(1, 12);
    expect(numbers()).toEqual(["1", "2", "3", "4", "5"]);
    expect(ellipses()).toBe(1);
  });

  it("shows_an_ellipsis_on_both_sides_in_the_middle", () => {
    renderPagination(6, 12);
    expect(numbers()).toEqual(["4", "5", "6", "7", "8"]);
    expect(ellipses()).toBe(2);
  });

  it("shows_no_ellipsis_when_all_pages_are_listed", () => {
    renderPagination(2, 4);
    expect(ellipses()).toBe(0);
  });

  it("disables_anterior_on_the_first_page", () => {
    renderPagination(1, 3);
    expect(screen.getByRole("button", { name: "Anterior" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Próximo" })).toBeEnabled();
  });

  it("disables_proximo_on_the_last_page", () => {
    renderPagination(3, 3);
    expect(screen.getByRole("button", { name: "Próximo" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Anterior" })).toBeEnabled();
  });

  it("marks_the_current_page_and_asks_for_the_chosen_one", async () => {
    const onPage = renderPagination(2, 5);
    expect(screen.getByRole("button", { name: "2" })).toHaveAttribute("aria-current", "page");
    await userEvent.click(screen.getByRole("button", { name: "4" }));
    expect(onPage).toHaveBeenCalledWith(4);
  });

  it("renders_nothing_for_a_single_page", () => {
    renderPagination(1, 1);
    expect(screen.queryByRole("navigation", { name: "Paginação" })).not.toBeInTheDocument();
  });
});
