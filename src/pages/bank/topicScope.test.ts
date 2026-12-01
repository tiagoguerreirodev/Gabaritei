import { describe, expect, it } from "vitest";
import { emptyBancoState } from "./filterUrl";
import { tree } from "./bankFixtures";
import { effectiveTopicIds, scopeOf } from "./topicScope";
import type { TopicScope } from "./topicScope";
import type { TopicTree } from "../../bindings/TopicTree";
import { stats } from "../../test/fixtures";

const matter = (name: string, ids: number[]) => ({
  name,
  stats: stats(0, 0, 0, 0),
  topics: ids.map((topicId) => ({
    topicId,
    name: `T${topicId}`,
    stats: stats(0, 0, 0, 0),
    trend: [],
  })),
});
const twoAreas: TopicTree = {
  questions: 0,
  areas: [
    { name: "A", stats: stats(0, 0, 0, 0), matters: [matter("M1", [1, 2]), matter("M2", [3])] },
    { name: "B", stats: stats(0, 0, 0, 0), matters: [matter("M3", [4])] },
  ],
};

describe("effectiveTopicIds", () => {
  it("keeps_an_area_without_a_chosen_matter_beside_a_narrowed_one", () => {
    const scope: TopicScope = { areas: ["A", "B"], matters: ["A › M1"], topicIds: [] };
    expect(effectiveTopicIds(twoAreas, scope)).toEqual([1, 2, 4]);
  });

  it("keeps_a_matter_without_a_chosen_topic_beside_a_narrowed_one", () => {
    const scope: TopicScope = { areas: ["A"], matters: ["A › M1", "A › M2"], topicIds: [2] };
    expect(effectiveTopicIds(twoAreas, scope)).toEqual([2, 3]);
  });
});

describe("scopeOf", () => {
  it("drops_areas_and_matters_the_tree_no_longer_has", () => {
    const state = { ...emptyBancoState, areas: ["Sumiu"], matters: ["Sumiu › X"] };
    expect(scopeOf(tree, state)).toEqual({ areas: [], matters: [], topicIds: [] });
  });
});
