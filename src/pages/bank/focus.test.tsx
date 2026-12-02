import { HashRouter, Route } from "@solidjs/router";
import { render, screen, waitFor } from "@solidjs/testing-library";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { PageCursor } from "../../bindings/PageCursor";
import type { QuestionCard } from "../../bindings/QuestionCard";
import Bank from "../Bank";
import { summary, tree } from "./bankFixtures";

const question = (id: string): QuestionCard => ({
  id,
  type: "multiple",
  stem: `Enunciado ${id}`,
  options: [
    { id: "a", text: "Opção A" },
    { id: "b", text: "Opção B" },
  ],
  image: null,
  imageAlt: null,
  flagged: false,
  last: null,
});

const PAGE_SIZE = 20;
const page = (first: number) =>
  Array.from({ length: PAGE_SIZE }, (_, index) => question(`q${first + index}`));

const cursor: PageCursor = { createdAt: "2026-01-01T00:00:00Z", rowid: 1 };

/** Two full pages: q1 to q20, then q21 to q40. */
function backend() {
  const calls: { command: string; args: unknown }[] = [];
  mockIPC((command, args) => {
    calls.push({ command, args });
    switch (command) {
      case "topics_tree":
        return tree;
      case "selection_summary":
        return summary;
      case "keyboard_shortcuts":
        return true;
      case "questions_page":
        return (args as { after: PageCursor | null }).after === null
          ? { items: page(1), next: cursor, total: 40 }
          : { items: page(21), next: null, total: 40 };
      case "answer_question":
        return {
          id: "r",
          questionId: (args as { questionId: string }).questionId,
          choice: (args as { choice: string }).choice,
          answeredAt: "2026-11-12T12:00:00Z",
          reveal: {
            answerId: "a",
            explanation: "Porque sim.",
            refs: [],
            annulled: false,
            outcome: "wrong",
            disputed: false,
          },
        };
    }
  });
  return calls;
}

const renderBank = (hash: string) => {
  window.location.hash = hash;
  render(() => (
    <HashRouter>
      <Route path="/" component={Bank} />
    </HashRouter>
  ));
};

const visibleStems = () =>
  screen.queryAllByText(/^Enunciado q/).filter((stem) => !stem.closest("[hidden]"));

beforeEach(() => {
  window.location.hash = "#/";
});

describe("Modo foco", () => {
  it("foco shows one question and moves with Próxima", async () => {
    backend();
    renderBank("#/?foco=1");
    await screen.findByText("Questão 1 de 40");
    expect(visibleStems().map((stem) => stem.textContent)).toEqual(["Enunciado q1"]);
    expect(screen.getByRole("button", { name: "Modo foco" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );

    await userEvent.click(screen.getByRole("button", { name: "Próxima" }));
    expect(screen.getByText("Questão 2 de 40")).toBeInTheDocument();
    expect(visibleStems().map((stem) => stem.textContent)).toEqual(["Enunciado q2"]);
  });

  it("foco removes the filter panel", async () => {
    backend();
    renderBank("#/?foco=1");
    await screen.findByText("Questão 1 de 40");
    expect(screen.queryByRole("form", { name: "Filtros" })).toBeNull();
  });

  it("Próxima past the last item loads the next page", async () => {
    const calls = backend();
    renderBank("#/?foco=1");
    await screen.findByText("Questão 1 de 40");
    await userEvent.keyboard("{ArrowRight>19/}");
    expect(screen.getByText("Questão 20 de 40")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Próxima" }));

    expect(await screen.findByText("Questão 21 de 40")).toBeInTheDocument();
    expect(visibleStems().map((stem) => stem.textContent)).toEqual(["Enunciado q21"]);
    const pageCalls = calls.filter((call) => call.command === "questions_page");
    expect(pageCalls.at(-1)?.args).toMatchObject({ after: cursor });

    await userEvent.click(screen.getByRole("button", { name: "Anterior" }));
    expect(await screen.findByText("Questão 20 de 40")).toBeInTheDocument();
    expect(visibleStems().map((stem) => stem.textContent)).toEqual(["Enunciado q20"]);
  });

  it("leaving foco returns to the list at the same question", async () => {
    backend();
    const scrollIntoView = vi.fn();
    Element.prototype.scrollIntoView = scrollIntoView;
    renderBank("#/?foco=1");
    await screen.findByText("Questão 1 de 40");
    await userEvent.click(screen.getByRole("button", { name: "Próxima" }));

    await userEvent.click(screen.getByRole("button", { name: "Modo foco" }));
    await waitFor(() => expect(scrollIntoView).toHaveBeenCalledTimes(1));
    const scrolled = scrollIntoView.mock.contexts[0] as HTMLElement;
    expect(scrolled).toContainElement(screen.getByLabelText("Questão 2"));
    expect(visibleStems()).toHaveLength(PAGE_SIZE);
    expect(window.location.hash).not.toContain("foco");
  });

  it("letter keys answer nothing in the list view", async () => {
    const calls = backend();
    renderBank("#/");
    await screen.findByText("Enunciado q1");
    await userEvent.keyboard("b{Enter}");
    expect(calls.map((call) => call.command)).not.toContain("answer_question");
    expect(screen.getAllByRole("button", { name: /Opção B/ })[0]).toHaveAttribute(
      "aria-pressed",
      "false",
    );
  });

  it("in foco, B then Enter answers B", async () => {
    const calls = backend();
    renderBank("#/?foco=1");
    await screen.findByText("Questão 1 de 40");
    await userEvent.keyboard("b");
    await userEvent.keyboard("{Enter}");

    await screen.findByText(/Gabarito: A/);
    const answer = calls.find((call) => call.command === "answer_question");
    expect(answer?.args).toEqual({ questionId: "q1", choice: "b" });
  });
});
