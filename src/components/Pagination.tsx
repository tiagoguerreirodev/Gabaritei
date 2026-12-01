import { For, Show } from "solid-js";

/** How many consecutive page numbers are listed at most. */
const WINDOW_SIZE = 5;

/** The page numbers to list: a window of consecutive pages that contains the current one. */
export function pageWindow(page: number, pages: number): number[] {
  const size = Math.min(WINDOW_SIZE, pages);
  const first = Math.max(1, Math.min(page - Math.floor(size / 2), pages - size + 1));
  return Array.from({ length: size }, (_, offset) => first + offset);
}

const chevronProps = {
  class: "icon",
  viewBox: "0 0 24 24",
  fill: "none",
  stroke: "currentColor",
  "stroke-width": 2,
  "stroke-linecap": "round",
  "stroke-linejoin": "round",
  "aria-hidden": true,
} as const;

/** Page navigation under a result list. Renders nothing when everything fits on one page. */
export default function Pagination(props: {
  page: number;
  pages: number;
  onPage: (page: number) => void;
}) {
  const numbers = () => pageWindow(props.page, props.pages);
  const hasEarlier = () => Math.min(...numbers()) > 1;
  const hasLater = () => Math.max(...numbers()) < props.pages;

  return (
    <Show when={props.pages > 1}>
      <nav class="pagination" aria-label="Paginação">
        <ul class="pagination-list">
          <li>
            <button
              type="button"
              class="pagination-link pagination-step"
              disabled={props.page <= 1}
              onClick={() => props.onPage(props.page - 1)}
            >
              <svg {...chevronProps}>
                <path d="m15 18-6-6 6-6" />
              </svg>
              <span>Anterior</span>
            </button>
          </li>
          <Show when={hasEarlier()}>
            <li>
              <span class="pagination-ellipsis" aria-hidden="true">
                …
              </span>
            </li>
          </Show>
          <For each={numbers()}>
            {(number) => (
              <li>
                <button
                  type="button"
                  class="pagination-link"
                  aria-current={number === props.page ? "page" : undefined}
                  onClick={() => props.onPage(number)}
                >
                  {number}
                </button>
              </li>
            )}
          </For>
          <Show when={hasLater()}>
            <li>
              <span class="pagination-ellipsis" aria-hidden="true">
                …
              </span>
            </li>
          </Show>
          <li>
            <button
              type="button"
              class="pagination-link pagination-step"
              disabled={props.page >= props.pages}
              onClick={() => props.onPage(props.page + 1)}
            >
              <span>Próximo</span>
              <svg {...chevronProps}>
                <path d="m9 18 6-6-6-6" />
              </svg>
            </button>
          </li>
        </ul>
      </nav>
    </Show>
  );
}
