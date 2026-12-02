import { render, screen, within } from "@solidjs/testing-library";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it } from "vitest";
import type { AnswerResult } from "../../bindings/AnswerResult";
import type { QuestionCard as QuestionCardData } from "../../bindings/QuestionCard";
import QuestionCard from "./QuestionCard";

const multiple = (id: string, overrides: Partial<QuestionCardData> = {}): QuestionCardData => ({
  id,
  type: "multiple",
  stem: `Enunciado ${id}`,
  options: [
    { id: "a", text: "Primeira opção" },
    { id: "b", text: "Segunda opção" },
  ],
  image: null,
  imageAlt: null,
  flagged: false,
  last: null,
  ...overrides,
});

const answered = (
  questionId: string,
  choice: string,
  explanation = "Porque sim.",
): AnswerResult => ({
  id: "answer-1",
  questionId,
  choice,
  answeredAt: "2026-11-12T12:00:00Z",
  reveal: {
    answerId: "b",
    explanation,
    refs: [],
    annulled: false,
    outcome: choice === "b" ? "correct" : "wrong",
    disputed: false,
  },
});

/** Records the commands sent; `answer_question` replies with the reveal for the choice. */
function backend(explanation = "Porque sim.", explainGate: Promise<void> = Promise.resolve()) {
  const calls: { command: string; args: unknown }[] = [];
  mockIPC(async (command, args) => {
    calls.push({ command, args });
    if (command === "answer_question") {
      const { questionId, choice } = args as { questionId: string; choice: string };
      return answered(questionId, choice, explanation);
    }
    if (command === "annul_answer" || command === "unannul_answer") {
      const annulled = command === "annul_answer";
      const base = answered("q1", "a");
      return {
        ...base,
        reveal: { ...base.reveal, annulled, outcome: annulled ? "annulled" : "wrong" },
      };
    }
    if (command === "recheck_ask") {
      return {
        verdict: "wrong",
        correctedKey: "a",
        reasoning: "A primeira está certa.",
        sources: [],
      };
    }
    if (command === "recheck_apply") {
      const base = answered("q1", "a");
      return { ...base, reveal: { ...base.reveal, answerId: "a", outcome: "correct" } };
    }
    if (command === "explain_ask") {
      await explainGate;
      const base = answered("q1", "a", explanation);
      return { ...base, reveal: { ...base.reveal, explanation: "Explicação nova.", refs: ["CF"] } };
    }
    return null;
  });
  return calls;
}

describe("QuestionCard", () => {
  it("choosing only marks; Responder locks and reveals", async () => {
    const calls = backend();
    const user = userEvent.setup();
    render(() => <QuestionCard card={multiple("q1")} number={1} />);

    await user.click(screen.getByRole("button", { name: /Primeira opção/ }));
    expect(calls).toEqual([]);
    expect(screen.getByRole("button", { name: /Primeira opção/ })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.queryByText("Porque sim.")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Responder" }));

    expect(await screen.findByText("Porque sim.")).toBeInTheDocument();
    expect(calls.map((c) => c.command)).toEqual(["answer_question"]);
    expect(calls[0]?.args).toEqual({ questionId: "q1", choice: "a" });
    expect(screen.getByText(/Você errou\./)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Primeira opção/ })).toBeDisabled();
    expect(screen.queryByRole("button", { name: "Responder" })).not.toBeInTheDocument();
  });

  it("Enter on a focused option answers it", async () => {
    const calls = backend();
    const user = userEvent.setup();
    render(() => <QuestionCard card={multiple("q1")} number={1} />);

    await user.click(screen.getByRole("button", { name: /Segunda opção/ }));
    await user.keyboard("{Enter}");

    expect(await screen.findByText(/Você acertou\./)).toBeInTheDocument();
    expect(calls.filter((c) => c.command === "answer_question")).toHaveLength(1);
  });

  it("the reveal of one card leaves the others clean", async () => {
    backend();
    const user = userEvent.setup();
    render(() => (
      <>
        <div data-testid="first">
          <QuestionCard card={multiple("q1")} number={1} />
        </div>
        <div data-testid="second">
          <QuestionCard card={multiple("q2")} number={2} />
        </div>
      </>
    ));

    const first = within(screen.getByTestId("first"));
    await user.click(first.getByRole("button", { name: /Segunda opção/ }));
    await user.click(first.getByRole("button", { name: "Responder" }));
    await first.findByText("Porque sim.");

    const second = within(screen.getByTestId("second"));
    expect(second.queryByText("Porque sim.")).not.toBeInTheDocument();
    expect(second.getByRole("button", { name: /Segunda opção/ })).toBeEnabled();
    expect(second.getByRole("button", { name: /Segunda opção/ })).toHaveAttribute(
      "aria-pressed",
      "false",
    );
  });

  it("the badge shows outcome and date, never the chosen option", () => {
    const boolean = multiple("q1", {
      type: "boolean",
      options: [
        { id: "certo", text: "Certo" },
        { id: "errado", text: "Errado" },
      ],
      last: { outcome: "wrong", answeredAt: "2026-11-12T12:00:00Z" },
    });
    render(() => <QuestionCard card={boolean} number={1} />);

    expect(screen.getByText("Você errou em 12/11")).toBeInTheDocument();
    for (const option of screen.getAllByRole("button", { name: /^(C|E)\s?(Certo|Errado)$/ })) {
      expect(option).toHaveAttribute("aria-pressed", "false");
      expect(option).toBeEnabled();
    }
  });

  it("shows the badge for a right answer", () => {
    const card = multiple("q1", {
      last: { outcome: "correct", answeredAt: "2026-11-12T12:00:00Z" },
    });
    render(() => <QuestionCard card={card} number={1} />);

    expect(screen.getByText("Você acertou em 12/11")).toBeInTheDocument();
  });

  it("nothing about the key renders before answering", async () => {
    backend();
    const user = userEvent.setup();
    const { container } = render(() => <QuestionCard card={multiple("q1")} number={1} />);

    await user.click(screen.getByRole("button", { name: /Primeira opção/ }));

    expect(container.querySelector(".is-correct, .is-wrong")).toBeNull();
    expect(screen.queryByText(/Gabarito/)).not.toBeInTheDocument();
    expect(screen.queryByText(/Explicação/)).not.toBeInTheDocument();
  });

  it("eliminating strikes an option and is not saved", async () => {
    const calls = backend();
    const user = userEvent.setup();
    render(() => <QuestionCard card={multiple("q1")} number={1} />);

    await user.click(screen.getByRole("button", { name: "Eliminar alternativa A" }));

    expect(screen.getByRole("button", { name: /Primeira opção/ })).toHaveClass("is-eliminated");
    expect(screen.getByRole("button", { name: "Restaurar alternativa A" })).toBeInTheDocument();
    expect(calls).toEqual([]);
  });

  it("each option sits in an option-row with its eliminate button first", () => {
    backend();
    render(() => <QuestionCard card={multiple("q1")} number={1} />);

    const row = screen.getByRole("button", { name: "Eliminar alternativa A" }).closest("li");

    expect(row).toHaveClass("option-row");
    expect(row?.firstElementChild).toBe(
      screen.getByRole("button", { name: "Eliminar alternativa A" }),
    );
  });

  it("flag toggles through setQuestionFlag", async () => {
    const calls = backend();
    const user = userEvent.setup();
    render(() => <QuestionCard card={multiple("q1")} number={1} />);

    await user.click(screen.getByRole("button", { name: "Sinalizar" }));

    expect(calls).toEqual([
      { command: "set_question_flag", args: { questionId: "q1", flagged: true } },
    ]);
    expect(await screen.findByRole("button", { name: /Sinalizada/ })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  it("Anular calls annulAnswer and shows the annulled state; Restaurar undoes it", async () => {
    const calls = backend();
    const user = userEvent.setup();
    render(() => <QuestionCard card={multiple("q1")} number={1} />);
    await user.click(screen.getByRole("button", { name: /Primeira opção/ }));
    await user.click(screen.getByRole("button", { name: "Responder" }));
    await screen.findByText("Porque sim.");

    await user.click(screen.getByRole("button", { name: "Anular" }));

    expect(calls.at(-1)).toEqual({ command: "annul_answer", args: { answerId: "answer-1" } });
    expect(await screen.findByText(/anulada/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Restaurar" }));

    expect(calls.at(-1)).toEqual({ command: "unannul_answer", args: { answerId: "answer-1" } });
    expect(await screen.findByText(/Você errou\./)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Anular" })).toBeInTheDocument();
  });

  it("Anular is not offered before answering", async () => {
    backend();
    const user = userEvent.setup();
    render(() => <QuestionCard card={multiple("q1")} number={1} />);
    await user.click(screen.getByRole("button", { name: /Primeira opção/ }));

    expect(screen.queryByRole("button", { name: "Anular" })).not.toBeInTheDocument();
  });

  it("Pedir revisão à IA shows the verdict and applying updates the key on this card", async () => {
    const calls = backend();
    const user = userEvent.setup();
    render(() => <QuestionCard card={multiple("q1")} number={1} />);
    await user.click(screen.getByRole("button", { name: /Primeira opção/ }));
    await user.click(screen.getByRole("button", { name: "Responder" }));
    await screen.findByText("Porque sim.");

    await user.click(screen.getByRole("button", { name: "Pedir revisão à IA" }));

    expect(await screen.findByText("A IA discorda do gabarito.")).toBeInTheDocument();
    expect(calls.at(-1)).toEqual({ command: "recheck_ask", args: { answerId: "answer-1" } });

    await user.click(screen.getByRole("button", { name: /Aplicar novo gabarito/ }));

    expect(calls.at(-1)).toEqual({ command: "recheck_apply", args: { answerId: "answer-1" } });
    expect(await screen.findByText(/Você acertou\./)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Pedir revisão à IA" })).toBeInTheDocument();
  });

  it("Explicar appears only without an explanation and fills it in", async () => {
    const calls = backend("");
    const user = userEvent.setup();
    render(() => <QuestionCard card={multiple("q1")} number={1} />);
    await user.click(screen.getByRole("button", { name: /Primeira opção/ }));
    await user.click(screen.getByRole("button", { name: "Responder" }));

    await user.click(await screen.findByRole("button", { name: "Explicar" }));

    expect(calls.at(-1)).toEqual({ command: "explain_ask", args: { answerId: "answer-1" } });
    expect(await screen.findByText("Explicação nova.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Explicar" })).not.toBeInTheDocument();
  });

  it("an explanation arriving after Anular keeps the card annulled", async () => {
    let release = () => {};
    const gate = new Promise<void>((resolve) => (release = resolve));
    backend("", gate);
    const user = userEvent.setup();
    render(() => <QuestionCard card={multiple("q1")} number={1} />);
    await user.click(screen.getByRole("button", { name: /Primeira opção/ }));
    await user.click(screen.getByRole("button", { name: "Responder" }));
    await user.click(await screen.findByRole("button", { name: "Explicar" }));

    await user.click(screen.getByRole("button", { name: "Anular" }));
    expect(await screen.findByRole("button", { name: "Restaurar" })).toBeInTheDocument();
    release();

    expect(await screen.findByText("Explicação nova.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Restaurar" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Anular" })).not.toBeInTheDocument();
  });

  it("Explicar is not offered when the explanation exists", async () => {
    backend();
    const user = userEvent.setup();
    render(() => <QuestionCard card={multiple("q1")} number={1} />);
    await user.click(screen.getByRole("button", { name: /Primeira opção/ }));
    await user.click(screen.getByRole("button", { name: "Responder" }));
    await screen.findByText("Porque sim.");

    expect(screen.queryByRole("button", { name: "Explicar" })).not.toBeInTheDocument();
  });

  it("after a key change, loading the page again shows the card clean", async () => {
    backend();
    const user = userEvent.setup();
    const first = render(() => <QuestionCard card={multiple("q1")} number={1} />);
    await user.click(screen.getByRole("button", { name: /Primeira opção/ }));
    await user.click(screen.getByRole("button", { name: "Responder" }));
    await user.click(await screen.findByRole("button", { name: "Pedir revisão à IA" }));
    await user.click(await screen.findByRole("button", { name: /Aplicar novo gabarito/ }));
    await screen.findByText(/Você acertou\./);
    first.unmount();

    render(() => <QuestionCard card={multiple("q1")} number={1} />);

    expect(screen.getByRole("button", { name: "Responder" })).toBeDisabled();
    expect(screen.queryByText(/Gabarito/)).not.toBeInTheDocument();
    expect(screen.queryByText("Porque sim.")).not.toBeInTheDocument();
  });
});
