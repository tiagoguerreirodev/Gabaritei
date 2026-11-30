import type { AreaCount } from "../../bindings/AreaCount";
import type { MatterCount } from "../../bindings/MatterCount";
import type { TopicCount } from "../../bindings/TopicCount";
import type { TopicId } from "../../bindings/TopicId";
import type { TopicTree } from "../../bindings/TopicTree";
import type { BancoState } from "./filterUrl";

/** One row of a filter menu: what is stored, what is shown and how many questions it holds. */
export interface MenuOption {
  value: string;
  label: string;
  questions: number;
}

/** What the Área, Matéria and Tópico menus have chosen. */
export interface TopicScope {
  areas: string[];
  matters: string[];
  topicIds: TopicId[];
}

/** A matter name is only unique inside its area. */
export const matterKey = (area: string, matter: string) => `${area} › ${matter}`;

/** The chosen values plus the area and matter of every chosen topic, so a topic link still fits. */
export function scopeOf(tree: TopicTree, state: BancoState): TopicScope {
  const topicIds = state.filter.topicIds;
  const areas = new Set(state.areas);
  const matters = new Set(state.matters);
  for (const area of tree.areas)
    for (const matter of area.matters)
      if (matter.topics.some((topic) => topicIds.includes(topic.topicId))) {
        areas.add(area.name);
        matters.add(matterKey(area.name, matter.name));
      }
  return pruneScope(tree, { areas: [...areas], matters: [...matters], topicIds });
}

/**
 * The topics the backend filters by. Each branch narrows to the deepest level chosen in it: an
 * area with no chosen matter keeps all its topics, and so does a matter with no chosen topic.
 */
export function effectiveTopicIds(tree: TopicTree, scope: TopicScope): TopicId[] {
  return tree.areas.flatMap((area) => {
    const areaChosen = scope.areas.includes(area.name);
    const areaNarrowed = area.matters.some((matter) =>
      scope.matters.includes(matterKey(area.name, matter.name)),
    );
    return area.matters.flatMap((matter) => {
      const allTopics = matter.topics.map((topic) => topic.topicId);
      const chosenTopics = allTopics.filter((id) => scope.topicIds.includes(id));
      if (chosenTopics.length > 0) return chosenTopics;
      const matterChosen = scope.matters.includes(matterKey(area.name, matter.name));
      return matterChosen || (areaChosen && !areaNarrowed) ? allTopics : [];
    });
  });
}

export function areaOptions(tree: TopicTree, counts: AreaCount[]): MenuOption[] {
  const byArea = new Map(counts.map((count) => [count.area, count.questions]));
  return tree.areas.map((area) => ({
    value: area.name,
    label: area.name,
    questions: byArea.get(area.name) ?? 0,
  }));
}

/** Matters of the chosen areas only. */
export function matterOptions(
  tree: TopicTree,
  counts: MatterCount[],
  areas: string[],
): MenuOption[] {
  const byMatter = new Map(
    counts.map((count) => [matterKey(count.area, count.matter), count.questions]),
  );
  return tree.areas
    .filter((area) => areas.includes(area.name))
    .flatMap((area) =>
      area.matters.map((matter) => {
        const value = matterKey(area.name, matter.name);
        return { value, label: matter.name, questions: byMatter.get(value) ?? 0 };
      }),
    );
}

/** Topics of the chosen matters only. */
export function topicOptions(
  tree: TopicTree,
  counts: TopicCount[],
  matters: string[],
): MenuOption[] {
  const byTopic = questionsByTopic(counts);
  return tree.areas.flatMap((area) =>
    area.matters
      .filter((matter) => matters.includes(matterKey(area.name, matter.name)))
      .flatMap((matter) =>
        matter.topics.map((topic) => ({
          value: String(topic.topicId),
          label: topic.name,
          questions: byTopic(topic.topicId),
        })),
      ),
  );
}

/**
 * Drops what the tree doesn't have (a renamed or removed value in an old link), chosen matters
 * outside the chosen areas, and topics outside the chosen matters.
 */
export function pruneScope(tree: TopicTree, scope: TopicScope): TopicScope {
  const areas = scope.areas.filter((name) => tree.areas.some((area) => area.name === name));
  const matters = scope.matters.filter((key) =>
    matterOptions(tree, [], areas).some((option) => option.value === key),
  );
  const allowed = topicOptions(tree, [], matters).map((option) => Number(option.value));
  return { areas, matters, topicIds: scope.topicIds.filter((id) => allowed.includes(id)) };
}

function questionsByTopic(counts: TopicCount[]) {
  const byId = new Map(counts.map((count) => [count.topicId, count.questions]));
  return (id: TopicId) => byId.get(id) ?? 0;
}
