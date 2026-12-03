import { For, Show } from "solid-js";
import type { StatusCount } from "../../bindings/StatusCount";
import type { StudyStatus } from "../../bindings/StudyStatus";
import { formatNumber } from "../../format";
import { studyStatusLabels } from "../../labels";
import { studyStatuses } from "./filterUrl";

/** Toggle buttons for the bar's statuses, each with how many questions it would give. */
export default function StatusFilter(props: {
  /** Without counts the buttons show no numbers. */
  counts?: StatusCount[];
  selected: StudyStatus[];
  onChange: (statuses: StudyStatus[]) => void;
}) {
  const questions = (status: StudyStatus) =>
    props.counts?.find((count) => count.status === status)?.questions ?? 0;
  const toggle = (status: StudyStatus) =>
    props.onChange(
      studyStatuses.filter((s) =>
        s === status ? !props.selected.includes(s) : props.selected.includes(s),
      ),
    );

  return (
    <fieldset class="filter-status">
      <legend>Status</legend>
      <For each={studyStatuses}>
        {(status) => (
          <button
            type="button"
            class="btn"
            aria-pressed={props.selected.includes(status)}
            onClick={() => toggle(status)}
          >
            {studyStatusLabels[status]}{" "}
            <Show when={props.counts}>
              <span class="badge badge-count">{formatNumber(questions(status))}</span>
            </Show>
          </button>
        )}
      </For>
    </fieldset>
  );
}
