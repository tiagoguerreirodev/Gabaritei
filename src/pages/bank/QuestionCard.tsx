import { For, Show, createSignal, untrack } from "solid-js";
import { api } from "../../api";
import type { AnswerResult } from "../../bindings/AnswerResult";
import type { LastAnswer } from "../../bindings/LastAnswer";
import type { QuestionCard as QuestionCardData } from "../../bindings/QuestionCard";
import QuestionImage from "../../components/QuestionImage";
import RichText from "../../components/RichText";
import { showError } from "../../components/toasts";
import { formatDayMonth, optionLetters } from "../../format";
import { outcomeText, questionTypeLabel } from "../../labels";

/** A card always loads clean; answering is a new record, never the stored one. */
type CardState = "clean" | { marked: string } | { answered: AnswerResult };

/**
 * One question in Banco's list. Choosing an option only marks it; Responder sends it and locks
 * this card, which then shows the key and explanation the backend returned. Before that, nothing
 * about the key is on the card: the badge carries only the outcome and the date.
 */
export default function QuestionCard(props: { card: QuestionCardData; number: number }) {
  const [state, setState] = createSignal<CardState>("clean");
  // Eliminations are a reading aid: local, never saved.
  const [eliminated, setEliminated] = createSignal<ReadonlySet<string>>(new Set());
  const [flagged, setFlagged] = createSignal(untrack(() => props.card.flagged));
  const [answering, setAnswering] = createSignal(false);
  const letters = () => optionLetters(props.card);

  const result = () => {
    const current = state();
    return typeof current === "object" && "answered" in current ? current.answered : null;
  };
  const marked = () => {
    const current = state();
    return typeof current === "object" && "marked" in current ? current.marked : null;
  };
  const reveal = () => result()?.reveal ?? null;
  const locked = () => result() !== null;
  // An annulled question is out of every score, so its options carry no right or wrong marks.
  const outcomeShown = () => {
    const revealed = reveal();
    return revealed !== null && revealed.outcome !== "annulled";
  };

  const mark = (optionId: string) => {
    if (!locked()) setState({ marked: optionId });
  };

  const answer = async (optionId: string) => {
    if (locked() || answering()) return;
    setAnswering(true);
    try {
      setState({ answered: await api.answerQuestion(props.card.id, optionId) });
    } catch (error) {
      showError(error);
    } finally {
      setAnswering(false);
    }
  };

  const toggleEliminated = (optionId: string) => {
    const next = new Set(eliminated());
    if (!next.delete(optionId)) next.add(optionId);
    setEliminated(next);
  };

  const toggleFlag = async () => {
    const next = !flagged();
    try {
      await api.setQuestionFlag(props.card.id, next);
      setFlagged(next);
    } catch (error) {
      showError(error);
    }
  };

  // Enter on one of this card's options answers with it; the browser would only click it again.
  const answerOnEnter = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || !(event.target instanceof HTMLElement)) return;
    const optionId = event.target.dataset.optionId;
    if (optionId === undefined) return;
    event.preventDefault();
    void answer(optionId);
  };

  return (
    <article
      class="card question-card"
      aria-label={`Questão ${props.number}`}
      onKeyDown={answerOnEnter}
    >
      <header class="question-card-header">
        <span class="label muted">{questionTypeLabel[props.card.type]}</span>
        <Show when={props.card.last}>{(last) => <LastAnswerBadge last={last()} />}</Show>
        <button
          type="button"
          class="btn btn-ghost"
          aria-pressed={flagged()}
          onClick={() => void toggleFlag()}
          title="Marcar para revisar"
        >
          <span aria-hidden="true">⚑ </span>
          {flagged() ? "Marcada" : "Marcar"}
        </button>
      </header>
      <RichText text={props.card.stem} />
      <Show when={props.card.image}>
        {(name) => <QuestionImage name={name()} alt={props.card.imageAlt ?? ""} />}
      </Show>
      <ol class="options">
        <For each={props.card.options}>
          {(option, index) => {
            const letter = () => letters()[index()];
            const selected = () => marked() === option.id || result()?.choice === option.id;
            const isKey = () => outcomeShown() && reveal()?.answerId === option.id;
            const isWrong = () => outcomeShown() && selected() && !isKey();
            const isEliminated = () => eliminated().has(option.id);
            return (
              <li>
                <button
                  type="button"
                  classList={{
                    option: true,
                    "is-selected": selected() && !outcomeShown(),
                    "is-eliminated": isEliminated(),
                    "is-correct": isKey(),
                    "is-wrong": isWrong(),
                  }}
                  data-option-id={option.id}
                  aria-pressed={selected()}
                  disabled={locked()}
                  onClick={() => mark(option.id)}
                >
                  <span
                    classList={{
                      bubble: true,
                      "is-filled": selected(),
                      "is-correct": isKey(),
                      "is-wrong": isWrong(),
                      "is-key": isKey() && !selected(),
                    }}
                  >
                    {letter()}
                  </span>
                  <RichText class="option-text" text={option.text} />
                  <Show when={isKey()}>
                    <span class="option-note">
                      <span aria-hidden="true">✓ </span>Gabarito
                    </span>
                  </Show>
                  <Show when={isWrong()}>
                    <span class="option-note">
                      <span aria-hidden="true">✗ </span>Sua resposta
                    </span>
                  </Show>
                </button>
                <button
                  type="button"
                  class="btn btn-ghost option-eliminate"
                  aria-label={`${isEliminated() ? "Restaurar" : "Eliminar"} alternativa ${letter()}`}
                  aria-pressed={isEliminated()}
                  disabled={locked()}
                  onClick={() => toggleEliminated(option.id)}
                >
                  ✕
                </button>
              </li>
            );
          }}
        </For>
      </ol>
      <Show when={!locked()}>
        <div class="confirm-row">
          <button
            type="button"
            class="btn btn-primary"
            disabled={marked() === null || answering()}
            onClick={() => {
              const optionId = marked();
              if (optionId !== null) void answer(optionId);
            }}
          >
            Responder
          </button>
        </div>
      </Show>
      <Show when={reveal()}>{(revealed) => <RevealSection reveal={revealed()} />}</Show>
    </article>
  );
}

function LastAnswerBadge(props: { last: LastAnswer }) {
  const text = () => {
    const date = formatDayMonth(props.last.answeredAt);
    switch (props.last.outcome) {
      case "correct":
        return `Você acertou em ${date}`;
      case "wrong":
        return `Você errou em ${date}`;
      case "blank":
        return `Em branco em ${date}`;
      case "annulled":
        return "Questão anulada";
    }
  };
  return <span class="badge">{text()}</span>;
}

function RevealSection(props: { reveal: NonNullable<AnswerResult["reveal"]> }) {
  return (
    <section class="explanation" aria-label="Gabarito e explicação">
      <p
        classList={{
          "explanation-verdict": true,
          "is-correct": props.reveal.outcome === "correct",
          "is-wrong": props.reveal.outcome === "wrong",
        }}
      >
        {outcomeText[props.reveal.outcome]}
      </p>
      <Show when={props.reveal.explanation.trim()}>
        <section>
          <span class="label">Explicação</span>
          <RichText class="explanation-body" text={props.reveal.explanation} />
        </section>
      </Show>
      <Show when={props.reveal.refs.length > 0}>
        <section>
          <span class="label">Referências</span>
          <ul class="explanation-refs">
            <For each={props.reveal.refs}>{(ref) => <li>{ref}</li>}</For>
          </ul>
        </section>
      </Show>
    </section>
  );
}
