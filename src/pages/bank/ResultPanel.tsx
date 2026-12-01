import { For, Show } from "solid-js";
import type { SelectionSummary } from "../../bindings/SelectionSummary";
import { formatNumber, questionCount } from "../../format";
import { studyStatusLabels } from "../../labels";

/** What the filters match: counts only. */
export default function ResultPanel(props: { summary: SelectionSummary }) {
  return (
    <section class="card result-panel" aria-label="Resultado">
      <div>
        <p class="result-count" aria-live="polite">
          {questionCount(props.summary.matching)}
        </p>
        <Show when={props.summary.inOpenAttempt > 0}>
          <p class="result-note">
            {formatNumber(props.summary.inOpenAttempt)} em tentativa aberta ficam de fora.
          </p>
        </Show>
      </div>
      <ul class="breakdown" aria-label="Por área e status">
        <For each={props.summary.byArea}>
          {(area) => (
            <li class="card card-compact stat">
              <span class="stat-name">{area.area}</span>
              <span class="stat-value">{formatNumber(area.questions)}</span>
            </li>
          )}
        </For>
        <For each={props.summary.byStatus}>
          {(status) => (
            <li class="card card-compact stat">
              <span class="stat-name">{studyStatusLabels[status.status]}</span>
              <span class="stat-value">{formatNumber(status.questions)}</span>
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}
