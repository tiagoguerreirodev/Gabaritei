import type { SelectionSummary } from "../../bindings/SelectionSummary";
import { questionCount } from "../../format";

/** What the filters match: counts only. */
export default function ResultPanel(props: { summary: SelectionSummary }) {
  return (
    <section class="card result-panel" aria-label="Resultado">
      <div>
        <p class="result-count" aria-live="polite">
          {questionCount(props.summary.matching)}
        </p>
      </div>
    </section>
  );
}
