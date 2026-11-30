import { A, useSearchParams } from "@solidjs/router";
import { For, Show, createEffect, createMemo, createResource } from "solid-js";
import { api } from "../api";
import type { FeedbackMode } from "../bindings/FeedbackMode";
import type { QuestionFilter } from "../bindings/QuestionFilter";
import type { SessionOrder } from "../bindings/SessionOrder";
import type { TopicTree } from "../bindings/TopicTree";
import { EmptyState, Loading, ResourceView } from "../components/states";
import NewTopicForm from "./bank/NewTopicForm";
import ResultPanel from "./bank/ResultPanel";
import ActiveFilters from "./bank/ActiveFilters";
import CollectionMenu from "./bank/CollectionMenu";
import StatusFilter from "./bank/StatusFilter";
import TopicMenus from "./bank/TopicMenus";
import { bancoSearch, emptyFilter, newSeed, parseBanco } from "./bank/filterUrl";
import type { BancoParams, BancoState } from "./bank/filterUrl";
import { presets } from "./bank/presets";
import { effectiveTopicIds, pruneScope, scopeOf } from "./bank/topicScope";
import type { TopicScope } from "./bank/topicScope";

const presetButtons = [
  { label: "Revisões de hoje", preset: presets.reviews },
  { label: "Caderno de erros", preset: presets.errors },
];

/** Choose questions by topic, status and caderno, see the counts, and start a session. */
export default function Bank() {
  const [params, setParams] = useSearchParams<BancoParams>();
  const state = createMemo(() => parseBanco(params));
  const filterKey = () => JSON.stringify(state().filter);

  const [tree, { refetch: refetchTree }] = createResource(() => api.topicsTree());
  /** The tree once loaded; reading a failed resource throws, so only a ready one is read. */
  const loadedTree = () => (tree.state === "ready" ? tree() : undefined);
  const scope = () => {
    const loaded = loadedTree();
    return loaded ? scopeOf(loaded, state()) : undefined;
  };
  /** The filter the backend counts: the menus' areas and matters stand for their topics. */
  const backendFilter = (): QuestionFilter | undefined => {
    const loaded = loadedTree();
    const chosen = scope();
    if (!loaded || !chosen) return undefined;
    return { ...state().filter, topicIds: effectiveTopicIds(loaded, chosen) };
  };
  const [summary, { refetch: refetchSummary }] = createResource(backendFilter, (filter) =>
    api.selectionSummary(filter),
  );
  /** The latest summary, or nothing if loading failed (reading a failed resource throws). */
  const currentSummary = () => (summary.error ? undefined : summary.latest);

  /** Any change but the page itself or the mode goes back to page 1 with a new seed. */
  const update = (change: Partial<BancoState>) => {
    const keepsPage = Object.keys(change).every((key) => ["page", "seed", "mode"].includes(key));
    const reset = keepsPage ? {} : { page: 1, seed: newSeed() };
    setParams(bancoSearch({ ...state(), ...reset, ...change }), { replace: true });
  };
  // The seed lives in the URL, so a remount or a finished session keeps the same pages.
  createEffect(() => {
    if (state().seed === null) update({ seed: newSeed() });
  });
  const updateFilter = (change: Partial<QuestionFilter>) =>
    update({ filter: { ...state().filter, ...change } });
  const updateScope = (loaded: TopicTree, chosen: TopicScope) => {
    const { areas, matters, topicIds } = pruneScope(loaded, chosen);
    update({ areas, matters, filter: { ...state().filter, topicIds } });
  };
  const clearFilters = () => update({ filter: emptyFilter, areas: [], matters: [] });

  const filtering = () =>
    filterKey() !== JSON.stringify(emptyFilter) ||
    state().areas.length > 0 ||
    state().matters.length > 0;
  const isPressed = (preset: Partial<BancoState>) =>
    JSON.stringify(preset.filter) === filterKey() &&
    preset.order === state().order &&
    state().areas.length === 0 &&
    state().matters.length === 0;

  return (
    <section class="page">
      <h1>Banco</h1>
      <ResourceView
        value={tree()?.areas.length ? tree() : undefined}
        error={() => tree.error}
        pending={tree.loading}
        retrying={tree.loading}
        onRetry={() => refetchTree()}
        placeholder={<Loading label="Carregando assuntos…" />}
        empty={
          <EmptyState
            title="Nenhuma questão no banco ainda."
            action={
              <A class="btn btn-primary" href="/gerar">
                Gerar questões
              </A>
            }
          >
            <p class="muted">
              Crie um assunto abaixo ou importe o banco do Caderno Local em Início ou em
              Configurações.
            </p>
          </EmptyState>
        }
      >
        {(loaded) => (
          <>
            <div class="bank-presets">
              <For each={presetButtons}>
                {({ label, preset }) => (
                  <button
                    type="button"
                    class="btn"
                    aria-pressed={isPressed(preset)}
                    onClick={() => update({ areas: [], matters: [], ...preset })}
                  >
                    {label}
                  </button>
                )}
              </For>
            </div>
            <div class="bank-layout">
              <form
                class="card filter-panel"
                aria-label="Filtros"
                onSubmit={(e) => e.preventDefault()}
              >
                <StatusFilter
                  counts={currentSummary()?.byStatus ?? []}
                  selected={state().filter.statuses}
                  onChange={(statuses) => updateFilter({ statuses })}
                />
                <div class="filter-selects">
                  <TopicMenus
                    tree={loaded()}
                    counts={currentSummary() ?? { areaChoices: [], matterChoices: [], byTopic: [] }}
                    scope={scope() ?? { areas: [], matters: [], topicIds: [] }}
                    onChange={(chosen) => updateScope(loaded(), chosen)}
                  />
                  <CollectionMenu
                    collectionId={state().filter.collectionId}
                    onChange={(collectionId) => updateFilter({ collectionId })}
                  />
                </div>
                <Show when={filtering()}>
                  <ActiveFilters
                    tree={loaded()}
                    scope={scope() ?? { areas: [], matters: [], topicIds: [] }}
                    statuses={state().filter.statuses}
                    collectionId={state().filter.collectionId}
                    attemptId={state().filter.attemptId}
                    onScope={(chosen) => updateScope(loaded(), chosen)}
                    onStatuses={(statuses) => updateFilter({ statuses })}
                    onCollection={(collectionId) => updateFilter({ collectionId })}
                    onClearAttempt={() => updateFilter({ attemptId: null })}
                    onClear={clearFilters}
                  />
                </Show>
              </form>
              <ResourceView
                value={currentSummary()}
                error={() => summary.error}
                pending={!currentSummary()}
                retrying={summary.loading}
                onRetry={() => refetchSummary()}
                placeholder={<Loading label="Contando questões…" />}
              >
                {(loadedSummary) => (
                  <Show
                    when={loadedSummary().matching > 0}
                    fallback={
                      <div class="card">
                        <EmptyState
                          title="Nenhuma questão com estes filtros."
                          action={
                            <Show when={filtering()}>
                              <button type="button" class="btn" onClick={clearFilters}>
                                Limpar filtros
                              </button>
                            </Show>
                          }
                        />
                      </div>
                    }
                  >
                    <ResultPanel
                      summary={loadedSummary()}
                      filter={backendFilter() ?? state().filter}
                      order={state().order}
                      mode={state().mode}
                      page={state().page}
                      perPage={state().perPage}
                      seed={state().seed ?? 0}
                      onPage={(page) => update({ page })}
                      onPerPage={(perPage) => update({ perPage })}
                      onOrder={(order: SessionOrder) => update({ order })}
                      onMode={(mode: FeedbackMode) => update({ mode })}
                    />
                  </Show>
                )}
              </ResourceView>
            </div>
          </>
        )}
      </ResourceView>
      <NewTopicForm tree={loadedTree()} onCreated={() => void refetchTree()} />
    </section>
  );
}
