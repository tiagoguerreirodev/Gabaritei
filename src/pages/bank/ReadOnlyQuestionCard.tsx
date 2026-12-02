import { For, Show } from "solid-js";
import type { QuestionCard } from "../../bindings/QuestionCard";
import QuestionImage from "../../components/QuestionImage";
import RichText from "../../components/RichText";
import { optionLetters } from "../../format";

/** A question as Banco lists it: stem, image and options, with no way to answer yet. */
export default function ReadOnlyQuestionCard(props: { card: QuestionCard; number: number }) {
  const letters = () => optionLetters(props.card);
  return (
    <article class="card question-card" aria-label={`Questão ${props.number}`}>
      <RichText text={props.card.stem} />
      <Show when={props.card.image}>
        {(name) => <QuestionImage name={name()} alt={props.card.imageAlt ?? ""} />}
      </Show>
      <ul class="question-card-options">
        <For each={props.card.options}>
          {(option, index) => (
            <li>
              <span class="question-card-letter">{letters()[index()]}</span>
              <RichText text={option.text} />
            </li>
          )}
        </For>
      </ul>
    </article>
  );
}
