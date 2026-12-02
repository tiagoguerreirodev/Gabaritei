import { For, Match, Show, Switch, createSignal } from "solid-js";
import type { QuestionCard } from "../../bindings/QuestionCard";
import type { RecheckView } from "../../bindings/RecheckView";
import { errorMessage, InlineError } from "../../components/states";
import { optionLetters } from "../../format";

type State =
  | { step: "idle" }
  | { step: "asking" }
  | { step: "done"; result: RecheckView }
  | { step: "error"; message: string };

const verdictText = {
  correct: "A IA confirmou o gabarito.",
  wrong: "A IA discorda do gabarito.",
  ambiguous: "A IA considera a questão ambígua.",
} as const;

/**
 * "Pedir revisão à IA" for an answered card. The AI's answer is only a proposal: the key changes
 * only if the user confirms.
 */
export default function RecheckPanel(props: {
  card: QuestionCard;
  /** Asks the AI. Resolves with its proposal. */
  onAsk: () => Promise<RecheckView>;
  /** The user confirmed the proposed key. */
  onApply: () => Promise<void>;
  /** The user kept the current key. */
  onDismiss: () => Promise<void>;
  onCancel: () => void;
}) {
  const [state, setState] = createSignal<State>({ step: "idle" });
  const error = () => {
    const current = state();
    return current.step === "error" ? current.message : undefined;
  };
  const proposal = () => {
    const current = state();
    return current.step === "done" ? current.result : undefined;
  };

  const ask = async () => {
    setState({ step: "asking" });
    try {
      setState({ step: "done", result: await props.onAsk() });
    } catch (failure) {
      setState({ step: "error", message: errorMessage(failure) });
    }
  };

  const close = async (action: () => Promise<void>) => {
    try {
      await action();
      setState({ step: "idle" });
    } catch (failure) {
      setState({ step: "error", message: errorMessage(failure) });
    }
  };

  const letter = (optionId: string | null) => {
    const index = props.card.options.findIndex((o) => o.id === optionId);
    return index >= 0 ? optionLetters(props.card)[index] : undefined;
  };

  return (
    <div class="ai-panel">
      <Switch>
        <Match when={state().step === "idle" || state().step === "error"}>
          <button type="button" class="btn" onClick={() => void ask()}>
            Pedir revisão à IA
          </button>
          <Show when={error()}>{(message) => <InlineError>{message()}</InlineError>}</Show>
        </Match>
        <Match when={state().step === "asking"}>
          <p role="status">Consultando a IA… isto pode levar alguns minutos.</p>
          <button type="button" class="btn" onClick={() => props.onCancel()}>
            Cancelar
          </button>
        </Match>
        <Match when={proposal()}>
          {(result) => (
            <section aria-label="Revisão da IA">
              <p>
                <strong>{verdictText[result().verdict]}</strong>
              </p>
              <Show when={result().correctedKey}>
                {(key) => (
                  <p>
                    Gabarito sugerido: <strong>{letter(key())}</strong>.
                  </p>
                )}
              </Show>
              <p>{result().reasoning}</p>
              <Show when={result().sources.length > 0}>
                <span class="label">Fontes</span>
                <ul class="explanation-refs">
                  <For each={result().sources}>{(source) => <li>{source}</li>}</For>
                </ul>
              </Show>
              <Show
                when={result().correctedKey}
                fallback={
                  <>
                    <Show when={result().verdict === "ambiguous"}>
                      <p class="muted">Se a questão estiver mal formulada, use “Anular”.</p>
                    </Show>
                    <button type="button" class="btn" onClick={() => void close(props.onDismiss)}>
                      Fechar
                    </button>
                  </>
                }
              >
                {(key) => (
                  <div class="explanation-actions">
                    <button
                      type="button"
                      class="btn btn-primary"
                      onClick={() => void close(props.onApply)}
                    >
                      Aplicar novo gabarito ({letter(key())})
                    </button>
                    <button type="button" class="btn" onClick={() => void close(props.onDismiss)}>
                      Manter o gabarito atual
                    </button>
                    <span class="muted">
                      A troca vale para todas as respostas, inclusive as anteriores.
                    </span>
                  </div>
                )}
              </Show>
            </section>
          )}
        </Match>
      </Switch>
    </div>
  );
}
