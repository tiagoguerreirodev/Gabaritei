import { A, useSearchParams } from "@solidjs/router";
import { For, Show, createComputed, createMemo, createResource, createSignal, on } from "solid-js";
import { api } from "../api";
import type { HistoryCursor } from "../bindings/HistoryCursor";
import type { HistoryDetail } from "../bindings/HistoryDetail";
import type { HistoryLine } from "../bindings/HistoryLine";
import type { Outcome } from "../bindings/Outcome";
import type { QuestionFilter } from "../bindings/QuestionFilter";
import QuestionFilterPanel from "../components/QuestionFilterPanel";
import { EmptyState, InlineError, Loading, ResourceView, errorMessage } from "../components/states";
import { formatDateTime } from "../format";
import QuestionCard from "./bank/QuestionCard";
import { bancoSearch, emptyFilter, parseBanco } from "./bank/filterUrl";
import type { BancoParams, BancoState } from "./bank/filterUrl";
import { effectiveTopicIds, scopeOf } from "./bank/topicScope";

const outcomeNames: Record<Outcome, string> = {
  correct: "Acertou",
  wrong: "Errou",
  blank: "Em branco",
  annulled: "Anulada",
};

/** The answers given so far, newest first, 20 at a time; a line opens into its revealed question. */
export default function History() {
  const [params, setParams] = useSearchParams<BancoParams>();
  const state = createMemo(() => parseBanco(params));
  const [tree, { refetch: refetchTree }] = createResource(() => api.topicsTree());

  const backendFilter = (): QuestionFilter | undefined => {
    if (tree.state !== "ready") return undefined;
    const loaded = tree();
    if (!loaded) return undefined;
    return { ...state().filter, topicIds: effectiveTopicIds(loaded, scopeOf(loaded, state())) };
  };
  const filtering = () =>
    JSON.stringify(state().filter) !== JSON.stringify(emptyFilter) ||
    state().areas.length > 0 ||
    state().matters.length > 0;
  const update = (next: BancoState) => setParams(bancoSearch(next), { replace: true });

  return (
    <section class="page">
      <h1>Histórico</h1>
      <ResourceView
        value={tree()}
        error={() => tree.error}
        pending={tree.loading}
        retrying={tree.loading}
        onRetry={() => refetchTree()}
        placeholder={<Loading label="Carregando assuntos…" />}
      >
        {(loaded) => (
          <div class="bank-layout">
            <QuestionFilterPanel tree={loaded()} state={state()} onChange={update} />
            <Show when={backendFilter()}>
              {(filter) => <AnswerLines filter={filter()} filtering={filtering()} />}
            </Show>
          </div>
        )}
      </ResourceView>
    </section>
  );
}

function AnswerLines(props: { filter: QuestionFilter; filtering: boolean }) {
  const [lines, setLines] = createSignal<HistoryLine[]>([]);
  const [next, setNext] = createSignal<HistoryCursor | null>(null);
  const [loaded, setLoaded] = createSignal(false);
  const [loading, setLoading] = createSignal(false);
  const [failure, setFailure] = createSignal<string>();
  // Answers of a filter that is no longer on screen must not land in the new list.
  let generation = 0;

  const load = async (filter: QuestionFilter, before?: HistoryCursor) => {
    const mine = ++generation;
    setLoading(true);
    setFailure(undefined);
    try {
      const page = await api.answerHistory(filter, before);
      if (mine !== generation) return;
      setLines((shown) => (before ? [...shown, ...page.items] : page.items));
      setNext(page.next);
      setLoaded(true);
    } catch (error) {
      if (mine === generation) setFailure(errorMessage(error));
    } finally {
      if (mine === generation) setLoading(false);
    }
  };

  createComputed(
    on(
      () => JSON.stringify(props.filter),
      () => {
        setLines([]);
        setNext(null);
        setLoaded(false);
        void load(props.filter);
      },
    ),
  );

  return (
    <div class="history-sections">
      <Show when={failure()}>{(message) => <InlineError>{message()}</InlineError>}</Show>
      <Show when={!loaded() && loading()}>
        <Loading label="Carregando respostas…" />
      </Show>
      <Show when={loaded() && lines().length === 0}>
        <EmptyState
          title={
            props.filtering
              ? "Nenhuma resposta com estes filtros."
              : "Nenhuma questão respondida ainda."
          }
          action={
            props.filtering ? undefined : (
              <A class="btn btn-primary" href="/banco">
                Abrir o Banco
              </A>
            )
          }
        />
      </Show>
      <Show when={lines().length > 0}>
        <ul class="history-list" aria-label="Respostas">
          <For each={lines()}>{(line) => <AnswerLine line={line} />}</For>
        </ul>
      </Show>
      <Show when={next()}>
        {(cursor) => (
          <div class="history-more">
            <button
              type="button"
              class="btn"
              disabled={loading()}
              onClick={() => void load(props.filter, cursor())}
            >
              Carregar mais
            </button>
          </div>
        )}
      </Show>
    </div>
  );
}

function AnswerLine(props: { line: HistoryLine }) {
  const [open, setOpen] = createSignal(false);
  const [detail, setDetail] = createSignal<HistoryDetail>();
  const [failure, setFailure] = createSignal<string>();

  const toggle = async () => {
    const opening = !open();
    setOpen(opening);
    if (!opening || detail()) return;
    setFailure(undefined);
    try {
      setDetail(await api.answerHistoryDetail(props.line.answerId));
    } catch (error) {
      setFailure(errorMessage(error));
    }
  };

  return (
    <li class="history-answer">
      <button
        type="button"
        class="history-answer-toggle"
        aria-expanded={open()}
        onClick={() => void toggle()}
      >
        <span>
          <span class="history-title">{props.line.topic}</span>
          <span class="history-stem">{props.line.stemStart}</span>
        </span>
        <span class="history-meta">
          <span class="history-score">{outcomeNames[props.line.outcome]}</span>
          <span>{formatDateTime(props.line.answeredAt)}</span>
        </span>
      </button>
      <Show when={open()}>
        <div class="history-open">
          <Show when={failure()}>{(message) => <InlineError>{message()}</InlineError>}</Show>
          <Show when={detail()}>
            {(opened) => <QuestionCard card={opened().card} number={1} initial={opened().answer} />}
          </Show>
        </div>
      </Show>
    </li>
  );
}
