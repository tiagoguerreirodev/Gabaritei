# Banco as the place to solve: design

Part 2 of 4 of the 2026-12-01 redesign. Depends on [standalone answers](2026-12-01-standalone-answers-design.md).

## Intent

Banco becomes a QConcursos-style question list. It opens already showing questions, with no filter. Filters only narrow the list. You answer right in the list. A *Modo Foco* shows one question at a time.

## Goals

- **Opening:** Banco opens showing every non-annulled question, with no filter applied.
- **Paging:**
  - 20 per page (my call), with page navigation.
  - Only the current page is loaded from the backend. Changing page loads that page.
  - Counts (total, by topic, by status, by area) stay as today, as numbers only.
- **Order:** only the default order, newest first (owner). There's no order picker and no *Aleatória*.
- **Filters:** topics, collection and status combine with AND, and the values inside a part combine with OR, as today. Statuses:
  - Kept: *Nunca resolvidas*, *Erradas* (latest answer wrong), *Sinalizadas*.
  - Added: *Acertadas* (latest answer correct). This is my proposal; the owner didn't object.
  - Removed: *Em branco* and *Revisão vencida*.
  - Removed: the past-attempt (*Refazer*) part of the filter.
  - The filter stays in the URL (`filterUrl.ts`). Old links with removed statuses or a `retry` part drop those parts silently.
- **Question card:**
  - Shows the stem, options and image (with alt text), plus a *Sinalizar* toggle.
  - Choosing an option only marks it. *Responder* (or `Enter`) locks the answer and reveals right / wrong, the key and the explanation, exactly like today's *Estudo* reveal.
  - The answer can't be changed afterwards.
  - Other cards in the list are untouched.
  - Eliminating options works while answering and isn't saved.
- **After the reveal:** *Anular*, *Pedir revisão à IA* and *Explicar* (when there's no explanation) work as today.
- **Already-answered questions appear clean,** ready to answer again (owner). A new answer is a new record.
  - My proposal: a small badge on the card, e.g. "Você errou em 12/11", from the latest answer's outcome and date. It must not reveal the key.
- **Modo Foco:**
  - Shows the current page's questions one at a time, with previous/next. Moving past the page edge loads the next page.
  - Turning it off returns to the list at the same question.
  - This replaces today's "Modo foco", which only hides the sidebar. My call: Foco also hides the sidebar, keeping that behavior.
- **Keyboard shortcuts** carry over **in Foco only** (my call, changed while planning): `A`–`E` or `C`/`E` to choose, `Enter` to answer, `F` to flag, `X` plus a letter to eliminate, `←`/`→` to move. In the list, only native focus and `Enter` on the focused card work, so a keypress is never applied to the wrong card.
- **Collections:** opening a collection (Banco › Cadernos, Início) opens Banco filtered by it.
- **Início:**
  - *Revisões de hoje* goes away.
  - Links to *Erradas* (from Desempenho *Treinar* and elsewhere) keep working.
  - The `/resolver/...` routes go away. Old attempt links redirect to Banco.

- **A card that stops matching the filter after you answer it** (e.g. under *Nunca resolvidas*) stays on the page until you change page or the filter. Nothing refreshes under you (my call, QConcursos-like). The builder picks offset vs. keyset paging so the next page doesn't skip questions.

## Non-goals

- Random order, a count picker, sessions, a finish step, a timer.

## Anti-goals

- **Spoilers:** the page DTO carries stem, options, image, flag and the latest-outcome badge data. It **never** carries the key, explanation or references. Those come only from the answer command's response. A component test covers both the list and Foco (AGENTS.md testing rule). Run the `spoiler-auditor` agent on this change.
- Loading the whole filtered set to page it client-side.

## Backend changes

- `selection` gains a paged query: `questions_page(conn, filter, page, page_size) -> { items: QuestionCard[], total }`, ordered newest first by `questions.created_at`. The legacy import wrote the same `created_at` for every migrated question (`bank/store.rs`), so a second sort key is needed; the builder picks it (provenance date, legacy order or id).
- The session-pick code (`pick`, allowed orders, held-by-open-attempt logic) is removed.
- Counts and facets stay, with *Acertadas* added and the removed statuses dropped.

## Spec updates (same PR)

- §3.1: Banco shows questions, never keys.
- §3.3: rewritten for list solving and Modo Foco.
- §3.5: *No page of its own* paragraph.

## Left to the builder

- Card layout, built from the existing design-system families (`option`, `explanation`, `card`, `bank`).
- Page navigation control (numbered vs. previous/next).
- How focus moves between cards for keyboard users.
