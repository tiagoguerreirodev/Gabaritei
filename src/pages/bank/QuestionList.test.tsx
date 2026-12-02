import { render, screen, waitFor } from "@solidjs/testing-library";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { createSignal } from "solid-js";
import { describe, expect, it, vi } from "vitest";
import type { PageCursor } from "../../bindings/PageCursor";
import type { QuestionCard } from "../../bindings/QuestionCard";
import type { QuestionFilter } from "../../bindings/QuestionFilter";
import type { QuestionPage } from "../../bindings/QuestionPage";
import QuestionList from "./QuestionList";

const noFilter: QuestionFilter = { topicIds: [], statuses: [], collectionId: null };

const card = (stem: string): QuestionCard => ({
  id: stem,
  type: "multiple",
  stem,
  options: [],
  image: null,
  imageAlt: null,
  flagged: false,
  last: null,
});

const cursor = (rowid: number): PageCursor => ({ createdAt: "2026-01-01T00:00:00Z", rowid });

/** 45 questions in three pages; a filter with a topic matches one question. */
function backend() {
  const calls: { filter: QuestionFilter; after: PageCursor | null }[] = [];
  mockIPC((command, args) => {
    if (command !== "questions_page") return;
    const { filter, after } = args as { filter: QuestionFilter; after: PageCursor | null };
    calls.push({ filter, after });
    const page: QuestionPage =
      filter.topicIds.length > 0
        ? { items: [card("Filtrada")], next: null, total: 1 }
        : after === null
          ? { items: [card("Primeira")], next: cursor(1), total: 45 }
          : after.rowid === 1
            ? { items: [card("Segunda")], next: cursor(2), total: 45 }
            : { items: [card("Terceira")], next: null, total: 45 };
    return page;
  });
  return calls;
}

const renderList = (filter: () => QuestionFilter, onClearFilters?: () => void) =>
  render(() => (
    <QuestionList
      filter={filter()}
      onClearFilters={onClearFilters}
      renderCard={(item) => <p>{item.stem}</p>}
    />
  ));

describe("QuestionList", () => {
  it("shows the first page on open with no filter", async () => {
    const calls = backend();
    renderList(() => noFilter);
    expect(await screen.findByText("Primeira")).toBeInTheDocument();
    expect(screen.getByText("Página 1 de 3")).toBeInTheDocument();
    expect(calls).toEqual([{ filter: noFilter, after: null }]);
    expect(screen.getByRole("button", { name: "Anterior" })).toBeDisabled();
  });

  it("next and previous move between pages", async () => {
    const calls = backend();
    renderList(() => noFilter);
    await userEvent.click(await screen.findByRole("button", { name: "Próxima" }));
    expect(await screen.findByText("Segunda")).toBeInTheDocument();
    expect(screen.getByText("Página 2 de 3")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Próxima" }));
    expect(await screen.findByText("Terceira")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Próxima" })).toBeDisabled();
    await userEvent.click(screen.getByRole("button", { name: "Anterior" }));
    expect(await screen.findByText("Segunda")).toBeInTheDocument();
    expect(calls.map((call) => call.after?.rowid ?? null)).toEqual([null, 1, 2, 1]);
  });

  it("clicking Próxima twice before the page arrives moves only one page", async () => {
    let releaseSecondPage: () => void = () => {};
    const calls: (PageCursor | null)[] = [];
    mockIPC((command, args) => {
      if (command !== "questions_page") return;
      const { after } = args as { after: PageCursor | null };
      calls.push(after);
      if (after === null) return { items: [card("Primeira")], next: cursor(1), total: 45 };
      return new Promise<QuestionPage>((resolve) => {
        releaseSecondPage = () => resolve({ items: [card("Segunda")], next: cursor(2), total: 45 });
      });
    });
    renderList(() => noFilter);
    const next = await screen.findByRole("button", { name: "Próxima" });
    await userEvent.click(next);
    await userEvent.click(next);
    releaseSecondPage();
    expect(await screen.findByText("Segunda")).toBeInTheDocument();
    expect(screen.getByText("Página 2 de 3")).toBeInTheDocument();
    expect(calls.map((after) => after?.rowid ?? null)).toEqual([null, 1]);
  });

  it("changing the filter goes back to page 1", async () => {
    backend();
    const [filter, setFilter] = createSignal(noFilter);
    // eslint-disable-next-line solid/reactivity -- the test drives the filter from outside
    renderList(() => filter());
    await userEvent.click(await screen.findByRole("button", { name: "Próxima" }));
    await screen.findByText("Página 2 de 3");
    setFilter({ ...noFilter, topicIds: [7] });
    expect(await screen.findByText("Filtrada")).toBeInTheDocument();
    expect(screen.queryByText("Segunda")).not.toBeInTheDocument();
    setFilter(noFilter);
    expect(await screen.findByText("Página 1 de 3")).toBeInTheDocument();
  });

  it("shows the empty state when nothing matches", async () => {
    mockIPC((command) => {
      if (command === "questions_page") return { items: [], next: null, total: 0 };
    });
    const onClear = vi.fn();
    renderList(() => ({ ...noFilter, statuses: ["wrong"] }), onClear);
    expect(await screen.findByText("Nenhuma questão com estes filtros.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Limpar filtros" }));
    await waitFor(() => expect(onClear).toHaveBeenCalledOnce());
  });
});
