import { HashRouter, Route } from "@solidjs/router";
import { render, screen, waitFor } from "@solidjs/testing-library";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { beforeEach, describe, expect, it } from "vitest";
import type { HistoryCursor } from "../bindings/HistoryCursor";
import type { HistoryLine } from "../bindings/HistoryLine";
import type { QuestionFilter } from "../bindings/QuestionFilter";
import { routes } from "../routes";
import { tree } from "./bank/bankFixtures";
import History from "./History";

const line = (n: number): HistoryLine => ({
  answerId: `a${n}`,
  questionId: `q${n}`,
  topic: "Constitucional › Controle",
  stemStart: `Enunciado ${n}`,
  outcome: n % 2 === 0 ? "wrong" : "correct",
  answeredAt: "2026-11-12T12:00:00Z",
});
const cursor = (n: number): HistoryCursor => ({ answeredAt: "2026-11-12T12:00:00Z", id: `a${n}` });

/** 45 answers in pages of 20, newest first; records the history calls it receives. */
function backend(total = 45) {
  const calls: { filter: QuestionFilter; before: HistoryCursor | null }[] = [];
  const commands: string[] = [];
  mockIPC((command, args) => {
    commands.push(command);
    if (command === "topics_tree") return tree;
    if (command === "answer_history") {
      const { filter, before } = args as { filter: QuestionFilter; before: HistoryCursor | null };
      calls.push({ filter, before });
      const start = before ? Number(before.id.slice(1)) : 0;
      const end = Math.min(start + 20, total);
      return {
        items: Array.from({ length: end - start }, (_, i) => line(start + i + 1)),
        next: end < total ? cursor(end) : null,
      };
    }
    if (command === "answer_history_detail") {
      return {
        card: {
          id: "q1",
          type: "multiple",
          stem: "Enunciado completo",
          options: [
            { id: "a", text: "Primeira opção" },
            { id: "b", text: "Segunda opção" },
          ],
          image: null,
          imageAlt: null,
          flagged: false,
          last: null,
        },
        answer: {
          id: "a1",
          questionId: "q1",
          choice: "a",
          answeredAt: "2026-11-12T12:00:00Z",
          reveal: {
            answerId: "b",
            explanation: "Porque sim.",
            refs: [],
            annulled: false,
            outcome: "wrong",
            disputed: false,
          },
        },
      };
    }
  });
  return { calls, commands };
}

const renderHistory = () =>
  render(() => (
    <HashRouter>
      <Route path="/" component={History} />
    </HashRouter>
  ));

beforeEach(() => {
  window.location.hash = "#/";
});

describe("Histórico", () => {
  it("loads nothing until opened, then the 20 latest", async () => {
    const { commands } = backend();
    expect(routes.find((route) => route.path === "/historico")).toMatchObject({
      label: "Histórico",
      menu: "main",
    });
    expect(commands).not.toContain("answer_history");
    renderHistory();
    expect(await screen.findAllByText(/^Enunciado \d+$/)).toHaveLength(20);
  });

  it("Carregar mais appends the next 20", async () => {
    const { calls } = backend();
    renderHistory();
    await screen.findAllByText(/^Enunciado \d+$/);
    await userEvent.click(screen.getByRole("button", { name: "Carregar mais" }));
    await waitFor(() => expect(screen.getAllByText(/^Enunciado \d+$/)).toHaveLength(40));
    expect(calls.at(-1)?.before).toEqual(cursor(20));
  });

  it("hides Carregar mais on the last page", async () => {
    backend(5);
    renderHistory();
    await screen.findAllByText(/^Enunciado \d+$/);
    expect(screen.queryByRole("button", { name: "Carregar mais" })).toBeNull();
  });

  it("changing the filter reloads from the start", async () => {
    const { calls } = backend();
    renderHistory();
    await screen.findAllByText(/^Enunciado \d+$/);
    await userEvent.click(screen.getByRole("button", { name: "Carregar mais" }));
    await waitFor(() => expect(screen.getAllByText(/^Enunciado \d+$/)).toHaveLength(40));
    await userEvent.click(screen.getByRole("button", { name: /^Erradas/ }));
    await waitFor(() => expect(calls.at(-1)?.filter.statuses).toEqual(["wrong"]));
    expect(calls.at(-1)?.before).toBeNull();
    await waitFor(() => expect(screen.getAllByText(/^Enunciado \d+$/)).toHaveLength(20));
  });

  it("uses Banco's URL keys", async () => {
    window.location.hash = "#/?status=wrong";
    const { calls } = backend();
    renderHistory();
    await screen.findAllByText(/^Enunciado \d+$/);
    expect(screen.getByRole("button", { name: /^Erradas/ })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(calls[0]?.filter.statuses).toEqual(["wrong"]);
  });

  it("opening a line shows the revealed question", async () => {
    backend();
    renderHistory();
    await userEvent.click(await screen.findByText("Enunciado 1"));
    expect(await screen.findByText(/Gabarito: B/)).toBeInTheDocument();
    expect(screen.getByText("Porque sim.")).toBeInTheDocument();
  });

  it("says so when nothing was answered yet", async () => {
    backend(0);
    renderHistory();
    expect(await screen.findByText("Nenhuma questão respondida ainda.")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Abrir o Banco" })).toHaveAttribute("href", "#/banco");
  });

  it("says so when no answer matches the filter", async () => {
    window.location.hash = "#/?status=wrong";
    backend(0);
    renderHistory();
    expect(await screen.findByText("Nenhuma resposta com estes filtros.")).toBeInTheDocument();
  });
});
