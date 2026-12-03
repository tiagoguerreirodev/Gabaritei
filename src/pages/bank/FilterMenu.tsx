import { For, Show, createSignal, createUniqueId, onCleanup } from "solid-js";
import { formatNumber } from "../../format";
import type { MenuOption } from "./topicScope";

/**
 * A drop-down of checkboxes with counts and a search box. `selected` holds option values; the
 * parent decides what a change means, so a single-choice menu just keeps the last value.
 * With `onSearch` the parent searches (long lists); without it the menu filters its own options.
 */
export default function FilterMenu(props: {
  label: string;
  searchLabel: string;
  options: MenuOption[];
  selected: string[];
  /** Hide each option's question count; defaults to showing it. */
  hideCounts?: boolean;
  /** Why the menu can't open yet, e.g. "Escolha uma matéria primeiro"; `undefined` when it can. */
  disabledReason?: string;
  onChange: (values: string[]) => void;
  onSearch?: (text: string) => void;
}) {
  const [open, setOpen] = createSignal(false);
  const [search, setSearch] = createSignal("");
  const menuId = createUniqueId();
  let root: HTMLDivElement | undefined;
  let trigger: HTMLButtonElement | undefined;

  const visible = () =>
    props.onSearch
      ? props.options
      : props.options.filter((option) => fold(option.label).includes(fold(search().trim())));

  const close = (restoreFocus: boolean) => {
    setOpen(false);
    if (restoreFocus) trigger?.focus();
  };
  const toggleOpen = () => (open() ? close(false) : setOpen(true));
  const toggleValue = (value: string, checked: boolean) =>
    props.onChange(
      checked ? [...props.selected, value] : props.selected.filter((chosen) => chosen !== value),
    );
  const changeSearch = (text: string) => {
    setSearch(text);
    props.onSearch?.(text);
  };

  const closeOnOutsideClick = (event: MouseEvent) => {
    if (open() && !root?.contains(event.target as Node)) close(false);
  };
  document.addEventListener("mousedown", closeOnOutsideClick);
  onCleanup(() => document.removeEventListener("mousedown", closeOnOutsideClick));

  return (
    <div
      class="filter-select"
      ref={root}
      onKeyDown={(event) => {
        if (event.key === "Escape" && open()) {
          event.stopPropagation();
          close(true);
        }
      }}
    >
      <button
        type="button"
        class="filter-select-trigger"
        ref={trigger}
        aria-haspopup="true"
        aria-expanded={open()}
        aria-controls={open() ? menuId : undefined}
        disabled={props.disabledReason !== undefined}
        title={props.disabledReason}
        onClick={toggleOpen}
      >
        <span class="filter-select-label">{props.label}</span>
        <Show when={props.selected.length > 0}>
          <span class="badge badge-count">{formatNumber(props.selected.length)}</span>
        </Show>
        <svg
          class="icon"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="m6 9 6 6 6-6" />
        </svg>
      </button>
      <Show when={open()}>
        <div class="filter-menu" id={menuId} role="group" aria-label={props.label}>
          <input
            class="input"
            type="search"
            placeholder={props.searchLabel}
            aria-label={props.searchLabel}
            value={search()}
            onInput={(event) => changeSearch(event.currentTarget.value)}
          />
          <ul class="filter-menu-list">
            <For each={visible()}>
              {(option) => (
                <li>
                  <label class="check-item">
                    <input
                      type="checkbox"
                      checked={props.selected.includes(option.value)}
                      onChange={(event) => toggleValue(option.value, event.currentTarget.checked)}
                    />
                    <span class="check-label">{option.label}</span>
                    <Show when={!props.hideCounts}>
                      <span class="check-count">{formatNumber(option.questions)}</span>
                    </Show>
                  </label>
                </li>
              )}
            </For>
          </ul>
        </div>
      </Show>
    </div>
  );
}

/** Lower case without accents, so "agua" finds "Água". */
function fold(text: string): string {
  return text
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase();
}
