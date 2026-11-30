import { For, Show, createResource, createSignal } from "solid-js";
import { api } from "../../api";
import type { FeedbackMode } from "../../bindings/FeedbackMode";
import type { PageSize } from "../../bindings/PageSize";
import type { QuestionFilter } from "../../bindings/QuestionFilter";
import type { SelectionSummary } from "../../bindings/SelectionSummary";
import type { SessionOrder } from "../../bindings/SessionOrder";
import type { SessionSource } from "../../bindings/SessionSource";
import { InlineError, errorMessage } from "../../components/states";
import { formatNumber, questionCount } from "../../format";
import { feedbackModes, modeHint, modeLabel, sessionOrderLabels } from "../../labels";
import { openAttempt } from "../../navigation";
import { pageSizes } from "./filterUrl";

const SEED_RANGE = 2 ** 31;

/** What the filters match (counts only) and the settings to start a session from it. */
export default function ResultPanel(props: {
  summary: SelectionSummary;
  filter: QuestionFilter;
  order: SessionOrder | null;
  mode: FeedbackMode;
  page: number;
  perPage: PageSize;
  /** `null` until a page is chosen; the panel then uses a seed of its own. */
  seed: number | null;
  onOrder: (order: SessionOrder) => void;
  onMode: (mode: FeedbackMode) => void;
  onPage: (page: number, seed: number) => void;
  onPerPage: (perPage: PageSize) => void;
}) {
  const [wholeCollection, setWholeCollection] = createSignal(true);
  const ownSeed = 1 + Math.floor(Math.random() * SEED_RANGE);
  const [busy, setBusy] = createSignal(false);
  const [startError, setStartError] = createSignal<string>();

  const available = () => props.summary.matching - props.summary.inOpenAttempt;
  const onlyCollection = () => {
    const { topicIds, statuses, collectionId, attemptId } = props.filter;
    return collectionId !== null && topicIds.length === 0 && statuses.length === 0 && !attemptId;
  };
  const startsWholeCollection = () => onlyCollection() && wholeCollection();
  const order = (): SessionOrder | undefined => {
    const allowed = props.summary.allowedOrders;
    return props.order && allowed.includes(props.order) ? props.order : allowed[0];
  };

  const [openAttemptId] = createResource(
    () => (startsWholeCollection() ? props.filter.collectionId : null),
    async (id) => (await api.collection(id)).attempts.find((a) => a.finishedAt === null)?.id,
  );

  const seed = () => props.seed ?? ownSeed;
  const pages = () =>
    props.summary.pagesBySize.find((entry) => entry.perPage === props.perPage)?.pages ?? 0;
  const pageValid = () => props.page >= 1 && props.page <= pages();
  const continuing = () => (startsWholeCollection() ? openAttemptId() : undefined);
  const blockedReason = () => {
    if (continuing()) return undefined;
    if (props.summary.matching === 0) return "Nenhuma questão com estes filtros.";
    if (available() === 0) return "Todas estas questões estão em uma tentativa aberta.";
    return undefined;
  };
  const canStart = () =>
    !busy() && !blockedReason() && (startsWholeCollection() || (pageValid() && !!order()));

  const source = (): SessionSource | undefined => {
    const { collectionId } = props.filter;
    if (startsWholeCollection() && collectionId) return { kind: "collection", collectionId };
    const chosenOrder = order();
    return chosenOrder
      ? {
          kind: "filter",
          filter: props.filter,
          order: chosenOrder,
          page: { page: props.page, perPage: props.perPage, seed: seed() },
        }
      : undefined;
  };

  const start = async () => {
    setStartError(undefined);
    const existing = continuing();
    if (existing) return openAttempt(existing);
    const chosen = source();
    if (!chosen) return;
    setBusy(true);
    try {
      const view = await api.sessionStart({ source: chosen, feedbackMode: props.mode });
      openAttempt(view.id);
    } catch (error) {
      setStartError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section class="card result-panel" aria-label="Resultado">
      <div>
        <p class="result-count" aria-live="polite">
          {questionCount(props.summary.matching)}
        </p>
        <Show when={props.summary.inOpenAttempt > 0}>
          <p class="result-note">
            {formatNumber(props.summary.inOpenAttempt)} em tentativa aberta ficam de fora.
          </p>
        </Show>
      </div>
      <form
        class="result-settings"
        onSubmit={(event) => {
          event.preventDefault();
          if (canStart() || continuing()) void start();
        }}
      >
        <Show when={onlyCollection()}>
          <fieldset class="radio-row">
            <legend>Questões</legend>
            <label>
              <input
                type="radio"
                name="collection-scope"
                checked={wholeCollection()}
                onChange={() => setWholeCollection(true)}
              />
              Todas as questões do caderno
            </label>
            <label>
              <input
                type="radio"
                name="collection-scope"
                checked={!wholeCollection()}
                onChange={() => setWholeCollection(false)}
              />
              Escolher uma página
            </label>
          </fieldset>
        </Show>
        <Show when={!startsWholeCollection() && available() > 0}>
          <div class="form-row">
            <label class="field">
              <span class="field-label">Por página</span>
              <select
                class="input"
                value={props.perPage}
                onChange={(event) => props.onPerPage(Number(event.currentTarget.value) as PageSize)}
              >
                <For each={pageSizes}>{(size) => <option value={size}>{size}</option>}</For>
              </select>
            </label>
            <label class="field">
              <span class="field-label">Ordem</span>
              <select
                class="input"
                value={order()}
                onChange={(event) => props.onOrder(event.currentTarget.value as SessionOrder)}
              >
                <For each={props.summary.allowedOrders}>
                  {(allowed) => <option value={allowed}>{sessionOrderLabels[allowed]}</option>}
                </For>
              </select>
            </label>
          </div>
        </Show>
        <Show when={!startsWholeCollection() && pages() > 1}>
          <nav class="pagination" aria-label="Páginas">
            <button
              type="button"
              class="btn"
              disabled={props.page <= 1}
              onClick={() => props.onPage(props.page - 1, seed())}
            >
              Anterior
            </button>
            <span aria-live="polite">
              Página {props.page} de {pages()}
            </span>
            <button
              type="button"
              class="btn"
              disabled={props.page >= pages()}
              onClick={() => props.onPage(props.page + 1, seed())}
            >
              Próxima
            </button>
          </nav>
        </Show>
        <fieldset class="radio-row">
          <legend>Modo</legend>
          <For each={feedbackModes}>
            {(mode) => (
              <label title={modeHint[mode]}>
                <input
                  type="radio"
                  name="feedback-mode"
                  checked={props.mode === mode}
                  onChange={() => props.onMode(mode)}
                />
                {modeLabel[mode]}
              </label>
            )}
          </For>
        </fieldset>
        <Show when={blockedReason()}>{(reason) => <p class="result-note">{reason()}</p>}</Show>
        <Show when={startError()}>{(message) => <InlineError>{message()}</InlineError>}</Show>
        <div class="result-actions">
          <button type="submit" class="btn btn-primary" disabled={!canStart() && !continuing()}>
            {continuing() ? "Continuar" : "Resolver estas"}
          </button>
        </div>
      </form>
    </section>
  );
}
