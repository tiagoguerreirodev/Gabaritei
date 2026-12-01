import type { HomeSummary } from "../../bindings/HomeSummary";
import type { WeakTopic } from "../../bindings/WeakTopic";

/** The one thing the home page puts first. */
export type TodayAction = { kind: "weakest"; topic: WeakTopic } | { kind: "start" };

/** Train the weakest topic; with none yet, start from the Banco. */
export function todayAction(summary: HomeSummary): TodayAction {
  if (summary.weakestTopic) return { kind: "weakest", topic: summary.weakestTopic };
  return { kind: "start" };
}
