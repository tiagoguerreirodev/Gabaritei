import { For, Show, createResource } from "solid-js";
import { api } from "../../api";
import type { AttemptId } from "../../bindings/AttemptId";
import type { CollectionId } from "../../bindings/CollectionId";
import type { StudyStatus } from "../../bindings/StudyStatus";
import type { TopicTree } from "../../bindings/TopicTree";
import { studyStatusLabels } from "../../labels";
import { matterKey } from "./topicScope";
import type { TopicScope } from "./topicScope";

/** *Filtrando por:* with one removable chip per chosen value, and *Limpar filtros* at the end. */
export default function ActiveFilters(props: {
  tree: TopicTree;
  scope: TopicScope;
  statuses: StudyStatus[];
  collectionId: CollectionId | null;
  attemptId: AttemptId | null;
  onScope: (scope: TopicScope) => void;
  onStatuses: (statuses: StudyStatus[]) => void;
  onCollection: (id: CollectionId | null) => void;
  onClearAttempt: () => void;
  onClear: () => void;
}) {
  const [collection] = createResource(
    () => props.collectionId,
    (id) => api.collection(id),
  );
  const [attempt] = createResource(
    () => props.attemptId,
    (id) => api.attempt(id),
  );
  const collectionTitle = () => (collection.error ? "Caderno" : (collection()?.title ?? "…"));
  const attemptTitle = () => (attempt.error ? "uma tentativa" : (attempt()?.title ?? "…"));
  const topicName = (id: number) =>
    props.tree.areas
      .flatMap((area) => area.matters.flatMap((matter) => matter.topics))
      .find((topic) => topic.topicId === id)?.name ?? "Assunto";
  const matterName = (key: string) =>
    props.tree.areas
      .flatMap((area) =>
        area.matters.map((matter) => ({ key: matterKey(area.name, matter.name), matter })),
      )
      .find((entry) => entry.key === key)?.matter.name ?? key;

  const without = <T,>(values: T[], removed: T) => values.filter((value) => value !== removed);
  const removeArea = (area: string) =>
    props.onScope({ ...props.scope, areas: without(props.scope.areas, area) });

  return (
    <div class="filter-active">
      <span class="filter-active-label">Filtrando por:</span>
      <div class="filter-active-chips">
        <For each={props.statuses}>
          {(status) => (
            <Chip
              text={studyStatusLabels[status]}
              onRemove={() => props.onStatuses(without(props.statuses, status))}
            />
          )}
        </For>
        <For each={props.scope.areas}>
          {(area) => <Chip text={area} onRemove={() => removeArea(area)} />}
        </For>
        <For each={props.scope.matters}>
          {(key) => (
            <Chip
              text={matterName(key)}
              onRemove={() =>
                props.onScope({ ...props.scope, matters: without(props.scope.matters, key) })
              }
            />
          )}
        </For>
        <For each={props.scope.topicIds}>
          {(id) => (
            <Chip
              text={topicName(id)}
              onRemove={() =>
                props.onScope({ ...props.scope, topicIds: without(props.scope.topicIds, id) })
              }
            />
          )}
        </For>
        <Show when={props.collectionId}>
          <Chip
            text={collectionTitle()}
            removeLabel="Remover caderno"
            onRemove={() => props.onCollection(null)}
          />
        </Show>
        <Show when={props.attemptId}>
          <Chip
            text={`Questões de: ${attemptTitle()}`}
            removeLabel="Remover tentativa"
            onRemove={props.onClearAttempt}
          />
        </Show>
      </div>
      <button type="button" class="btn btn-link is-inline" onClick={() => props.onClear()}>
        Limpar filtros
      </button>
    </div>
  );
}

function Chip(props: { text: string; removeLabel?: string; onRemove: () => void }) {
  return (
    <span class="filter-chip">
      <span class="filter-chip-text">{props.text}</span>
      <button
        type="button"
        class="filter-chip-remove"
        aria-label={props.removeLabel ?? `Remover ${props.text}`}
        onClick={() => props.onRemove()}
      >
        ✕
      </button>
    </span>
  );
}
