import {
  For,
  Show,
  createComputed,
  createMemo,
  createResource,
  createSignal,
  type JSX,
} from "solid-js";
import { api } from "../../api";
import type { PageCursor } from "../../bindings/PageCursor";
import type { QuestionCard } from "../../bindings/QuestionCard";
import type { QuestionFilter } from "../../bindings/QuestionFilter";
import { EmptyState, Loading, ResourceView } from "../../components/states";

/** Questions per page; the backend's `PAGE_SIZE`. */
const PAGE_SIZE = 20;

/**
 * Cursors of the pages visited so far for one filter: `cursors[n - 1]` opens page `n`, and
 * the first is always `null`. Keeping the filter with them drops the trail when it changes.
 */
interface Trail {
  filterKey: string;
  cursors: (PageCursor | null)[];
}

/** One page of the questions a filter matches, with Anterior and Próxima under it. */
export default function QuestionList(props: {
  filter: QuestionFilter;
  renderCard: (card: QuestionCard, index: number) => JSX.Element;
  /** Offered in the empty state when given. */
  onClearFilters?: () => void;
}) {
  const filterKey = createMemo(() => JSON.stringify(props.filter));
  const [visited, setVisited] = createSignal<Trail>({ filterKey: "", cursors: [null] });
  // Forget the pages of the old filter, so coming back to it starts at page 1.
  createComputed(() => setVisited({ filterKey: filterKey(), cursors: [null] }));
  const trail = (): Trail =>
    visited().filterKey === filterKey() ? visited() : { filterKey: filterKey(), cursors: [null] };
  const page = () => trail().cursors.length;
  const source = () => ({ filter: props.filter, after: trail().cursors[page() - 1] ?? null });
  const [questions, { refetch }] = createResource(source, ({ filter, after }) =>
    api.questionsPage(filter, after),
  );
  /** The page on screen; the previous one stays until the next arrives. */
  const current = () => (questions.error ? undefined : questions.latest);

  const goNext = () => {
    const next = current()?.next;
    if (next) setVisited({ ...trail(), cursors: [...trail().cursors, next] });
  };
  const goPrevious = () => setVisited({ ...trail(), cursors: trail().cursors.slice(0, -1) });

  return (
    <ResourceView
      value={current()}
      error={() => questions.error}
      pending={!current()}
      retrying={questions.loading}
      onRetry={() => refetch()}
      placeholder={<Loading label="Carregando questões…" />}
    >
      {(loaded) => (
        <Show
          when={loaded().total > 0}
          fallback={
            <div class="card">
              <EmptyState
                title="Nenhuma questão com estes filtros."
                action={
                  <Show when={props.onClearFilters}>
                    {(clear) => (
                      <button type="button" class="btn" onClick={() => clear()()}>
                        Limpar filtros
                      </button>
                    )}
                  </Show>
                }
              />
            </div>
          }
        >
          <div class="question-list">
            <ol class="question-list-items" aria-label="Questões">
              <For each={loaded().items}>
                {(card, index) => (
                  <li>{props.renderCard(card, (page() - 1) * PAGE_SIZE + index())}</li>
                )}
              </For>
            </ol>
            <nav class="question-pager" aria-label="Páginas">
              <button type="button" class="btn" disabled={page() <= 1} onClick={goPrevious}>
                Anterior
              </button>
              <span class="question-pager-text" aria-live="polite">
                Página {page()} de {Math.max(1, Math.ceil(loaded().total / PAGE_SIZE))}
              </span>
              <button type="button" class="btn" disabled={!loaded().next} onClick={goNext}>
                Próxima
              </button>
            </nav>
          </div>
        </Show>
      )}
    </ResourceView>
  );
}
