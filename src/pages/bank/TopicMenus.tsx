import type { SelectionSummary } from "../../bindings/SelectionSummary";
import type { TopicTree } from "../../bindings/TopicTree";
import FilterMenu from "./FilterMenu";
import { areaOptions, matterOptions, pruneScope, topicOptions } from "./topicScope";
import type { TopicScope } from "./topicScope";

/** The Área, Matéria and Tópico menus; each one lists only what its parent menu chose. */
export default function TopicMenus(props: {
  tree: TopicTree;
  counts: Pick<SelectionSummary, "areaChoices" | "matterChoices" | "byTopic">;
  /** Hide the numbers of questions, for screens that have no counts. */
  hideCounts?: boolean;
  scope: TopicScope;
  onChange: (scope: TopicScope) => void;
}) {
  const change = (change: Partial<TopicScope>) =>
    props.onChange(pruneScope(props.tree, { ...props.scope, ...change }));

  return (
    <>
      <FilterMenu
        label="Área"
        searchLabel="Buscar área"
        options={areaOptions(props.tree, props.counts.areaChoices)}
        hideCounts={props.hideCounts}
        selected={props.scope.areas}
        onChange={(areas) => change({ areas })}
      />
      <FilterMenu
        label="Matéria"
        searchLabel="Buscar matéria"
        options={matterOptions(props.tree, props.counts.matterChoices, props.scope.areas)}
        hideCounts={props.hideCounts}
        selected={props.scope.matters}
        disabledReason={props.scope.areas.length === 0 ? "Escolha uma área primeiro" : undefined}
        onChange={(matters) => change({ matters })}
      />
      <FilterMenu
        label="Tópico"
        searchLabel="Buscar tópico"
        options={topicOptions(props.tree, props.counts.byTopic, props.scope.matters)}
        hideCounts={props.hideCounts}
        selected={props.scope.topicIds.map(String)}
        disabledReason={
          props.scope.matters.length === 0 ? "Escolha uma matéria primeiro" : undefined
        }
        onChange={(topicIds) => change({ topicIds: topicIds.map(Number) })}
      />
    </>
  );
}
