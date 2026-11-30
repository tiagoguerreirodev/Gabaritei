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
  return { areas: [...areas], matters: [...matters], topicIds };
}

/** The topics the backend filters by: the narrowest level the user chose. */
export function effectiveTopicIds(tree: TopicTree, scope: TopicScope): TopicId[] {
  if (scope.topicIds.length > 0) return scope.topicIds;
  const chosen = scope.matters.length > 0 ? scope.matters : scope.areas;
  const level = scope.matters.length > 0 ? "matter" : "area";
  return tree.areas.flatMap((area) =>
    area.matters.flatMap((matter) => {
      const key = level === "matter" ? matterKey(area.name, matter.name) : area.name;
      return chosen.includes(key) ? matter.topics.map((topic) => topic.topicId) : [];
    }),
  );
}

export function areaOptions(tree: TopicTree, counts: TopicCount[]): MenuOption[] {
  const byTopic = questionsByTopic(counts);
  return tree.areas.map((area) => ({
    value: area.name,
    label: area.name,
    questions: sum(area.matters.flatMap((m) => m.topics).map((t) => byTopic(t.topicId))),
  }));
}

/** Matters of the chosen areas only. */
export function matterOptions(
  tree: TopicTree,
  counts: TopicCount[],
  areas: string[],
): MenuOption[] {
  const byTopic = questionsByTopic(counts);
  return tree.areas
    .filter((area) => areas.includes(area.name))
    .flatMap((area) =>
      area.matters.map((matter) => ({
        value: matterKey(area.name, matter.name),
        label: matter.name,
        questions: sum(matter.topics.map((t) => byTopic(t.topicId))),
      })),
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

/** Drops chosen matters outside the chosen areas, and topics outside the chosen matters. */
export function pruneScope(tree: TopicTree, scope: TopicScope): TopicScope {
  const matters = scope.matters.filter((key) =>
    matterOptions(tree, [], scope.areas).some((option) => option.value === key),
  );
  const allowed = topicOptions(tree, [], matters).map((option) => Number(option.value));
  return { ...scope, matters, topicIds: scope.topicIds.filter((id) => allowed.includes(id)) };
}

function questionsByTopic(counts: TopicCount[]) {
  const byId = new Map(counts.map((count) => [count.topicId, count.questions]));
  return (id: TopicId) => byId.get(id) ?? 0;
}

function sum(values: number[]): number {
  return values.reduce((total, value) => total + value, 0);
}
