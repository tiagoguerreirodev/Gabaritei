import { render, screen, waitFor, within } from "@solidjs/testing-library";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { SelectionSummary } from "../../bindings/SelectionSummary";
import ResultPanel from "./ResultPanel";
import { summary } from "./bankFixtures";
import { emptyFilter } from "./filterUrl";

function backend(options: { openAttempt?: string; startError?: string } = {}) {
  const started: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "collection") {
      const finished = "2026-11-01T00:00:00.000Z";
      return {
        id: "c-1",
        attempts: [
          { id: "old", finishedAt: finished },
          ...(options.openAttempt ? [{ id: options.openAttempt, finishedAt: null }] : []),
        ],
      };
    }
    if (command === "session_start") {
      started.push((args as { request: unknown }).request);
      // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors
      if (options.startError) return Promise.reject({ message: options.startError });
      return { id: "att-1" };
    }
  });
  return started;
}

const onPage = vi.fn();
const onPerPage = vi.fn();

const renderPanel = (
  overrides: { summary?: SelectionSummary; filter?: typeof emptyFilter; page?: number } = {},
) =>
  render(() => (
    <ResultPanel
      summary={overrides.summary ?? summary}
      filter={overrides.filter ?? emptyFilter}
      order="random"
      mode="study"
      page={overrides.page ?? 1}
      perPage={20}
      seed={7}
      onOrder={vi.fn()}
      onMode={vi.fn()}
      onPage={onPage}
      onPerPage={onPerPage}
    />
  ));

beforeEach(() => {
  window.location.hash = "";
});

describe("ResultPanel", () => {
  it("shows_the_total_without_question_text", () => {
    backend();
    renderPanel();
    expect(screen.getByText("140 questões")).toBeInTheDocument();
    expect(screen.queryByText("Direito")).not.toBeInTheDocument();
  });

  it("asks_for_the_page_size", async () => {
    backend();
    renderPanel({ page: 2 });
    await userEvent.selectOptions(screen.getByLabelText("Por página"), "10");
    expect(onPerPage).toHaveBeenCalledWith(10);
  });

  it("shows_no_breakdown_and_no_note_about_open_attempts", () => {
    backend();
    renderPanel({ summary: { ...summary, inOpenAttempt: 3 } });
    expect(screen.queryByText(/em tentativa aberta ficam de fora/)).not.toBeInTheDocument();
    expect(screen.queryByRole("list", { name: "Por área e status" })).not.toBeInTheDocument();
  });

  it("moves_between_pages_from_the_pagination", async () => {
    backend();
    renderPanel({ page: 2 });
    await userEvent.click(screen.getByRole("button", { name: "Próximo" }));
    expect(onPage).toHaveBeenCalledWith(3);
    expect(screen.getByRole("button", { name: "2" })).toHaveAttribute("aria-current", "page");
  });

  it("hides_the_pagination_when_everything_fits_on_one_page", () => {
    backend();
    renderPanel({ summary: { ...summary, pagesBySize: [{ perPage: 20, pages: 1 }] } });
    expect(screen.queryByRole("navigation", { name: "Paginação" })).not.toBeInTheDocument();
  });

  it("hides_the_pagination_for_a_whole_caderno", () => {
    backend();
    renderPanel({ filter: { ...emptyFilter, collectionId: "c-1" } });
    expect(screen.queryByRole("navigation", { name: "Paginação" })).not.toBeInTheDocument();
  });

  it("offers_only_the_allowed_orders", () => {
    backend();
    renderPanel();
    const options = within(screen.getByLabelText("Ordem"))
      .getAllByRole("option")
      .map((option) => option.textContent);
    expect(options).toEqual(["Não vistas primeiro", "Aleatória"]);
  });

  it("starts_a_filter_session_with_the_current_page_and_order", async () => {
    const started = backend();
    renderPanel();
    await userEvent.click(await screen.findByRole("button", { name: "Filtrar" }));
    await waitFor(() => expect(started).toHaveLength(1));
    expect(started[0]).toEqual({
      source: {
        kind: "filter",
        filter: emptyFilter,
        order: "random",
        page: { page: 1, perPage: 20, seed: 7 },
      },
      feedbackMode: "study",
    });
    await waitFor(() => expect(window.location.hash).toBe("#/resolver?tentativa=att-1"));
  });

  it("starts_the_whole_caderno_as_a_collection_attempt", async () => {
    const started = backend();
    renderPanel({ filter: { ...emptyFilter, collectionId: "c-1" } });
    await userEvent.click(await screen.findByRole("button", { name: "Filtrar" }));
    await waitFor(() => expect(started).toHaveLength(1));
    expect(started[0]).toEqual({
      source: { kind: "collection", collectionId: "c-1" },
      feedbackMode: "study",
    });
  });

  it("continues_the_open_attempt_of_a_whole_caderno", async () => {
    const started = backend({ openAttempt: "att-open" });
    renderPanel({ filter: { ...emptyFilter, collectionId: "c-1" } });
    await userEvent.click(await screen.findByRole("button", { name: "Continuar" }));
    expect(window.location.hash).toBe("#/resolver?tentativa=att-open");
    expect(started).toEqual([]);
  });

  it("disables_start_when_nothing_is_available", () => {
    backend();
    renderPanel({ summary: { ...summary, matching: 3, inOpenAttempt: 3 } });
    expect(screen.getByRole("button", { name: "Filtrar" })).toBeDisabled();
    expect(screen.getByText("Todas estas questões estão em uma tentativa aberta.")).toBeVisible();
  });

  it("shows_a_start_error_inline", async () => {
    backend({ startError: "Falhou ao começar." });
    renderPanel();
    await userEvent.click(await screen.findByRole("button", { name: "Filtrar" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Falhou ao começar.");
  });
});
