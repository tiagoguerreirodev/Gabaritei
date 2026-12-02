import { createEffect, createSignal, onCleanup, onMount, type Accessor } from "solid-js";
import type { QuestionCard } from "../../bindings/QuestionCard";
import { optionLetters } from "../../format";
import { loadShortcuts, shortcutsEnabled } from "../../shortcuts";

/** What the keys do to the question in Foco; the card supplies the actions. */
export interface CardShortcutActions {
  /** Keys act only while this holds: the card is the one on screen in Foco. */
  active: Accessor<boolean>;
  card: Accessor<Pick<QuestionCard, "type" | "options">>;
  locked: Accessor<boolean>;
  hasMarked: Accessor<boolean>;
  mark: (optionId: string) => void;
  answerMarked: () => void;
  toggleEliminated: (optionId: string) => void;
  toggleFlag: () => void;
  /** ← and → move between questions. */
  move: (delta: number) => void;
}

const typing = (target: EventTarget | null) =>
  target instanceof HTMLElement &&
  (target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName));

/**
 * Keyboard shortcuts of Foco: A–E (C/E in Certo/Errado) mark an option, Enter answers, X then a
 * letter eliminates, F flags and the arrows move. In the list nothing is bound.
 */
export default function useCardShortcuts(actions: CardShortcutActions) {
  // After X, the next letter eliminates instead of marking.
  const [eliminating, setEliminating] = createSignal(false);

  const optionFor = (key: string) => {
    const card = actions.card();
    return card.options[optionLetters(card).indexOf(key)];
  };

  const handleLetter = (key: string): boolean => {
    const option = optionFor(key);
    if (eliminating()) {
      setEliminating(false);
      if (!option) return false;
      actions.toggleEliminated(option.id);
      return true;
    }
    if (key === "X") {
      setEliminating(true);
      return true;
    }
    if (key === "F") {
      actions.toggleFlag();
      return true;
    }
    if (!option) return false;
    actions.mark(option.id);
    return true;
  };

  const handleEnter = (target: EventTarget | null): boolean => {
    // A focused button keeps Enter for its own action, except the option that was just marked.
    const onOtherButton =
      target instanceof HTMLButtonElement && !target.matches(".option[aria-pressed=true]");
    if (!actions.hasMarked() || onOtherButton) return false;
    actions.answerMarked();
    return true;
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (!actions.active() || event.defaultPrevented) return;
    if (event.ctrlKey || event.metaKey || event.altKey || typing(event.target)) return;
    if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
      if (!shortcutsEnabled()) return;
      event.preventDefault();
      actions.move(event.key === "ArrowLeft" ? -1 : 1);
      return;
    }
    // A held key would answer, toggle or flag over and over.
    if (actions.locked() || event.repeat) return;
    const handled =
      event.key === "Enter"
        ? handleEnter(event.target)
        : shortcutsEnabled() && !event.shiftKey && handleLetter(event.key.toUpperCase());
    if (handled) event.preventDefault();
  };

  // The saved on/off choice is read only once a card is actually in Foco.
  createEffect(() => {
    if (actions.active()) void loadShortcuts();
  });
  onMount(() => {
    window.addEventListener("keydown", onKeyDown);
  });
  onCleanup(() => window.removeEventListener("keydown", onKeyDown));
}
