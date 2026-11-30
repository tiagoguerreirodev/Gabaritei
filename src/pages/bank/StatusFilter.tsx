import { For } from "solid-js";
import type { StatusCount } from "../../bindings/StatusCount";
import type { StudyStatus } from "../../bindings/StudyStatus";
import { formatNumber } from "../../format";
import { studyStatusLabels } from "../../labels";
import { studyStatuses } from "./filterUrl";

/**
 * The statuses the bar offers. *Em branco* and *Revisão vencida* still filter, but only presets
 * and the URL set them; they show as chips.
 */
export const barStatuses: StudyStatus[] = ["unseen", "wrong", "flagged"];

/** Toggle buttons for the bar's statuses, each with how many questions it would give. */
export default function StatusFilter(props: {
  counts: StatusCount[];
  selected: StudyStatus[];
  onChange: (statuses: StudyStatus[]) => void;
}) {
  const questions = (status: StudyStatus) =>
    props.counts.find((count) => count.status === status)?.questions ?? 0;
  const toggle = (status: StudyStatus) =>
    props.onChange(
      studyStatuses.filter((s) =>
        s === status ? !props.selected.includes(s) : props.selected.includes(s),
      ),
    );

  return (
    <fieldset class="filter-status">
      <legend>Status</legend>
      <For each={barStatuses}>
        {(status) => (
          <button
            type="button"
            class="btn"
            aria-pressed={props.selected.includes(status)}
            onClick={() => toggle(status)}
          >
            {studyStatusLabels[status]}{" "}
            <span class="badge badge-count">{formatNumber(questions(status))}</span>
          </button>
        )}
      </For>
    </fieldset>
  );
}
