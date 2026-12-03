import { Show } from "solid-js";
import type { QuestionFilter } from "../bindings/QuestionFilter";
import type { SelectionSummary } from "../bindings/SelectionSummary";
import type { TopicTree } from "../bindings/TopicTree";
import ActiveFilters from "../pages/bank/ActiveFilters";
import CollectionMenu from "../pages/bank/CollectionMenu";
import StatusFilter from "../pages/bank/StatusFilter";
import TopicMenus from "../pages/bank/TopicMenus";
import { emptyBancoState, emptyFilter } from "../pages/bank/filterUrl";
import type { BancoState } from "../pages/bank/filterUrl";
import { pruneScope, scopeOf } from "../pages/bank/topicScope";
import type { TopicScope } from "../pages/bank/topicScope";

const noCounts: Pick<SelectionSummary, "areaChoices" | "matterChoices" | "byTopic"> = {
  areaChoices: [],
  matterChoices: [],
  byTopic: [],
};

/**
 * The topic, status and caderno filters with their active chips and "Limpar filtros".
 * `state` holds the menus' area and matter choices as well as the filter itself. Without
 * `counts` the numbers are hidden.
 */
export default function QuestionFilterPanel(props: {
  tree: TopicTree;
  counts?: SelectionSummary;
  state: BancoState;
  onChange: (state: BancoState) => void;
}) {
  const scope = () => scopeOf(props.tree, props.state);
  const filtering = () =>
    JSON.stringify(props.state.filter) !== JSON.stringify(emptyFilter) ||
    props.state.areas.length > 0 ||
    props.state.matters.length > 0;

  const updateFilter = (change: Partial<QuestionFilter>) =>
    props.onChange({ ...props.state, filter: { ...props.state.filter, ...change } });
  const updateScope = (chosen: TopicScope) => {
    const { areas, matters, topicIds } = pruneScope(props.tree, chosen);
    props.onChange({ areas, matters, filter: { ...props.state.filter, topicIds } });
  };

  return (
    <form class="card filter-panel" aria-label="Filtros" onSubmit={(e) => e.preventDefault()}>
      <StatusFilter
        counts={props.counts?.byStatus}
        selected={props.state.filter.statuses}
        onChange={(statuses) => updateFilter({ statuses })}
      />
      <div class="filter-selects">
        <TopicMenus
          tree={props.tree}
          counts={props.counts ?? noCounts}
          hideCounts={props.counts === undefined}
          scope={scope()}
          onChange={updateScope}
        />
        <CollectionMenu
          collectionId={props.state.filter.collectionId}
          onChange={(collectionId) => updateFilter({ collectionId })}
        />
      </div>
      <Show when={filtering()}>
        <ActiveFilters
          tree={props.tree}
          scope={scope()}
          statuses={props.state.filter.statuses}
          collectionId={props.state.filter.collectionId}
          onScope={updateScope}
          onStatuses={(statuses) => updateFilter({ statuses })}
          onCollection={(collectionId) => updateFilter({ collectionId })}
          onClear={() => props.onChange(emptyBancoState)}
        />
      </Show>
    </form>
  );
}
