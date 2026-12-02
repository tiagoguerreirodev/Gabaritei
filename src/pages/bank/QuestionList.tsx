import {
  For,
  Show,
  createComputed,
  createMemo,
  createResource,
  createEffect,
  createSignal,
  on,
  type JSX,
} from "solid-js";
import { api } from "../../api";
import type { PageCursor } from "../../bindings/PageCursor";
import type { QuestionCard } from "../../bindings/QuestionCard";
import type { QuestionFilter } from "../../bindings/QuestionFilter";
import { EmptyState, Loading, ResourceView } from "../../components/states";
import type { FocusControl } from "./QuestionCard";

/** Questions per page; the backend's `PAGE_SIZE`. */
const PAGE_SIZE = 20;

/**
 * One page of the questions a filter matches, with Anterior and Próxima under it. In Foco only
 * one question of the page shows, and Anterior and Próxima walk through the pages too.
 */
export default function QuestionList(props: {
  filter: QuestionFilter;
  /** Foco: one question at a time. */
  focus?: boolean;
  renderCard: (card: QuestionCard, index: number, focus: FocusControl) => JSX.Element;
  /** Offered in the empty state when given. */
  onClearFilters?: () => void;
}) {
  const filterKey = createMemo(() => JSON.stringify(props.filter));
  /** Cursors of the pages visited: `cursors[n - 1]` opens page `n`, and the first is `null`. */
  const [cursors, setCursors] = createSignal<(PageCursor | null)[]>([null]);
  // Forget the pages of the old filter, so coming back to it starts at page 1.
  createComputed(() => {
    filterKey();
    setCursors([null]);
  });
  const page = () => cursors().length;
  const source = () => ({ filter: props.filter, after: cursors()[page() - 1] ?? null });
  const [questions, { refetch }] = createResource(source, ({ filter, after }) =>
    api.questionsPage(filter, after),
  );
  /** The page on screen; the previous one stays until the next arrives, with the pager disabled. */
  const current = () => (questions.error ? undefined : questions.latest);

  /** Foco: the question on screen, as an index into the page. */
  const [position, setPosition] = createSignal(0);
  /** The page number of the items on screen; `page()` already moves while the next one loads. */
  const [shownPage, setShownPage] = createSignal(1);
  /** Set when Anterior crosses to the previous page, which then opens at its last question. */
  let landOnLast = false;
  // A page that arrives opens at its first question, or its last one when walking backwards.
  createComputed(
    on(current, (arrived) => {
      if (!arrived) return;
      setShownPage(page());
      setPosition(landOnLast ? Math.max(0, arrived.items.length - 1) : 0);
      landOnLast = false;
    }),
  );
  // Leaving Foco returns to the list at the question that was on screen.
  let listItems: HTMLOListElement | undefined;
  createEffect(
    on(
      () => props.focus,
      (focus) => {
        if (focus === false) listItems?.children[position()]?.scrollIntoView({ block: "start" });
      },
      { defer: true },
    ),
  );

  const lastPosition = () => (current()?.items.length ?? 1) - 1;
  const canGoNext = () => !questions.loading && (position() < lastPosition() || !!current()?.next);
  const canGoPrevious = () => !questions.loading && (position() > 0 || page() > 1);
  const moveFocus = (delta: number) => {
    if (delta > 0 && canGoNext()) {
      if (position() < lastPosition()) setPosition(position() + 1);
      else goNext();
    } else if (delta < 0 && canGoPrevious()) {
      if (position() > 0) setPosition(position() - 1);
      else {
        landOnLast = true;
        goPrevious();
      }
    }
  };

  const goNext = () => {
    const next = current()?.next;
    if (next) setCursors([...cursors(), next]);
  };
  const goPrevious = () => setCursors(cursors().slice(0, -1));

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
            <ol class="question-list-items" aria-label="Questões" ref={listItems}>
              <For each={loaded().items}>
                {(card, index) => (
                  <li hidden={props.focus && index() !== position()}>
                    {props.renderCard(card, (page() - 1) * PAGE_SIZE + index(), {
                      active: !!props.focus && index() === position(),
                      move: moveFocus,
                    })}
                  </li>
                )}
              </For>
            </ol>
            <Show
              when={props.focus}
              fallback={
                <nav class="question-pager" aria-label="Páginas">
                  <button
                    type="button"
                    class="btn"
                    disabled={questions.loading || page() <= 1}
                    onClick={goPrevious}
                  >
                    Anterior
                  </button>
                  <span class="question-pager-text" aria-live="polite">
                    Página {page()} de {Math.max(1, Math.ceil(loaded().total / PAGE_SIZE))}
                  </span>
                  <button
                    type="button"
                    class="btn"
                    disabled={questions.loading || !loaded().next}
                    onClick={goNext}
                  >
                    Próxima
                  </button>
                </nav>
              }
            >
              <nav class="question-pager" aria-label="Questões, uma por vez">
                <button
                  type="button"
                  class="btn"
                  disabled={!canGoPrevious()}
                  onClick={() => moveFocus(-1)}
                >
                  Anterior
                </button>
                <span class="question-pager-text" aria-live="polite">
                  Questão {(shownPage() - 1) * PAGE_SIZE + position() + 1} de {loaded().total}
                </span>
                <button
                  type="button"
                  class="btn"
                  disabled={!canGoNext()}
                  onClick={() => moveFocus(1)}
                >
                  Próxima
                </button>
              </nav>
              <p class="muted">
                Atalhos: letras marcam, Enter responde, X e uma letra eliminam, F sinaliza, ← e →
                mudam de questão.
              </p>
            </Show>
          </div>
        </Show>
      )}
    </ResourceView>
  );
}
