import { createEffect, createSignal, on, onCleanup, type Accessor } from "solid-js";

const [open, setOpen] = createSignal(false);

/** Foco is on in Banco: the sidebar is hidden so the page reads like an exam sheet. */
export const focusMode = open;

/** Keeps `focusMode()` in step with `on()` while the calling component is mounted. */
export function useFocusMode(on_: Accessor<boolean>) {
  createEffect(on(on_, (value) => setOpen(value)));
  onCleanup(() => setOpen(false));
}
