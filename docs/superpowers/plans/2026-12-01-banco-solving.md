# Banco Solving Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Banco opens with a paged list of questions (no filter), the filter narrows it, you answer right on each card, and *Modo Foco* shows one question at a time.

**Architecture:**
- A keyset-paged query in `selection` returns spoiler-free question cards for the current filter, newest first.
- The frontend rebuilds the question card, adapting the old `QuestionCard.tsx`, `RecheckPanel.tsx`, `mergeExplanation.ts` and `useResolverShortcuts.ts`. Part 1 deleted them in gabaritei#75; recover them with `git show <sha-before-#75>^:src/pages/solve/<file>`, using the commit named in #75's closing comment.
- Answering goes through part 1's `answerQuestion`, and the reveal through its `AnswerResult`.

**Tech Stack:** Rust (rusqlite, ts-rs), Solid 1.9 + `@solidjs/router` 0.15, Vitest + jsdom.

**Spec:** `docs/superpowers/specs/2026-12-01-banco-solving-design.md`. It builds on part 1 (`docs/superpowers/plans/2026-12-01-standalone-answers.md`, Kanzo gabaritei#70–#79), which must be merged first.

## Global Constraints

- **No spoilers (rule 1):** the page DTO never carries `answer_id` (the key), `explanation` or `refs`. Those come only from `answerQuestion`, `recheckApply` and `explainAsk`, which return an `AnswerResult`.
- **Page size 20.** Order: `questions.created_at DESC, questions.rowid DESC`. The legacy import gave every migrated question the same `created_at`, and `rowid` keeps the import order. There's no order picker and no *Aleatória* (owner).
- **Opening state:** Banco opens with no filter and shows every non-annulled question.
- **Already-answered questions appear clean** (owner). Answering again creates a new answer.
- **Statuses:** `StudyStatus = { Unseen, Wrong, Correct, Flagged }`, labeled *Nunca resolvidas*, *Erradas*, *Acertadas* and *Sinalizadas*. `Correct` means the latest answer is right under the current key.
- **Persistence:** eliminated options are per-card UI state and never saved.
- **CSS:** new or changed classes must go into **both** `docs/design-system/components/bundle.css` and the matching `src/styles/ds/<family>.css`, or `src/styles/dsDrift.test.ts` fails. Screen-only layout goes in `src/styles/` outside `ds/`.
- **Text:** UI text is pt-BR; code and commits are English.
- **Checks:** each task ends green on the full Rust and frontend checks listed in AGENTS.md. Commit the regenerated `src/bindings/`.
- **Review:** run the `spoiler-auditor` agent on Tasks 1, 3 and 4.

## Review Focus

1. **A boolean (Certo/Errado) question with a "Você errou em …" badge** must show only the outcome and the date, never which option was chosen. Otherwise the key can be inferred. Test in Task 3.
2. **A card answered under the *Nunca resolvidas* filter, followed by *Próxima*,** must not skip questions. Keyset paging resumes after the last card shown. Test in Task 1.
3. **Opening a page after a re-check changed a key** shows a clean card; nothing stale is cached. Test in Task 4.
4. **Turning Foco off** returns to the list scrolled to the same question. Test in Task 5.
5. **Pressing a letter key in the list view** must not answer anything. Shortcuts act only in Foco (my call; see Task 5). Test in Task 5.

---

### Task 1: Paged question cards in `selection`, plus the *Acertadas* status

**Files:**
- Create: `src-tauri/src/selection/page.rs`, with tests in the same module.
- Modify:
  - `src-tauri/src/selection.rs` (`StudyStatus::Correct`, facts);
  - `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`;
  - `src/api.ts`, `src/labels.ts` (label *Acertadas*);
  - `src/pages/bank/filterUrl.ts` (`studyStatuses` gains `correct`).

**Interfaces:**
- Produces:

```rust
pub struct QuestionCard {            // TS-exported, camelCase
    pub id: QuestionId,
    #[serde(rename = "type")] pub kind: QuestionType,
    pub stem: String,
    pub options: Vec<QuestionOption>,
    pub image: Option<String>,
    pub image_alt: Option<String>,
    pub flagged: bool,
    pub last: Option<LastAnswer>,    // the latest answer, for the badge
}
pub struct LastAnswer { pub outcome: Outcome, pub answered_at: String } // never the choice
pub struct PageCursor { pub created_at: String, pub rowid: i64 }        // opaque to the UI
pub struct QuestionPage { pub items: Vec<QuestionCard>, pub next: Option<PageCursor>, pub total: u32 }
pub const PAGE_SIZE: u32 = 20;
pub fn page(conn: &Connection, filter: &QuestionFilter, after: Option<&PageCursor>)
    -> AppResult<QuestionPage>;
```

- Command: `questions_page(filter, after: Option<PageCursor>) -> QuestionPage`.
- `api.ts`: `questionsPage(filter, after)`.
- `total` is the full match count (the same number as `SelectionSummary.matching`).

- [ ] **Step 1: Write the failing tests** in `selection/page.rs`:
  - `page_lists_newest_first_with_import_order_as_tiebreak`: three questions with the same `created_at`, inserted q1, q2, q3, come back as `[q3, q2, q1]`.
  - `page_returns_twenty_and_a_cursor`: 25 questions give 20 items with `next` set. The page after that cursor gives 5 items with `next` `None`.
  - `next_page_does_not_skip_after_answers_change_the_filter`:
    1. Take 25 unseen questions and the `Unseen` filter, and load page 1.
    2. Answer all 20 of them.
    3. Load the page after the cursor. It gives exactly the 5 unanswered questions that come after them.
  - `annulled_questions_are_left_out`.
  - `card_never_carries_the_key`: serialize a page to `serde_json::Value`. No item has the keys `answerId`, `explanation` or `refs`, and `last` has only `outcome` and `answeredAt`.
  - `correct_status_means_the_latest_answer_is_right`.
- [ ] **Step 2: Run** `cargo test --manifest-path src-tauri/Cargo.toml selection::page`. Expected: FAIL.
- [ ] **Step 3: Implement** `page()`.
  - Reuse the filter facts `selection` already builds (topics, collection, statuses) to get the matching ids.
  - Then run one query for the 20 rows with `(created_at, rowid) < (cursor)`, ordered `created_at DESC, rowid DESC`, `LIMIT 20`.
  - Get `last` from a single latest-answer-per-question query over the page's ids, not one query per row (AGENTS.md performance rule).
  - Add the command, the `api.ts` function and the *Acertadas* label.
- [ ] **Step 4: Run** the full checks. Expected: PASS.
- [ ] **Step 5: Run the `spoiler-auditor` agent**, then commit `feat: page Banco questions without their keys`.

### Task 2: Banco shows the question list with paging

**Files:**
- Create: `src/pages/bank/QuestionList.tsx` and `src/pages/bank/QuestionList.test.tsx`.
- Modify:
  - `src/pages/Bank.tsx`: the list replaces the session panel area, and `ResultPanel` keeps only the counts (rename it `ResultCounts` if it no longer starts anything);
  - `src/pages/bank/filterUrl.ts` (the state is only `filter`; `order` and `mode` are gone after part 1);
  - `src/styles/ds/bank.css` and `bundle.css` (list and pager).

**Interfaces:**
- Consumes: `api.questionsPage` (Task 1).
- Produces:
  - `QuestionList(props: { filter: QuestionFilter; renderCard: (card: QuestionCard, index: number) => JSX.Element })`. It owns the cursor stack and the page number, and resets both when `filter` changes.
  - The pager shows *Anterior*, *Próxima* and "Página N de M", where `M = ceil(total / 20)`. *Anterior* pops the cursor stack.
  - In this task the card is a read-only stub: stem, options and image.

- [ ] **Step 1: Write the failing tests** in `QuestionList.test.tsx`, using a mocked `api`:
  - `shows the first page on open with no filter`: `questionsPage` is called with the empty filter and `null`, and 20 stems render.
  - `next and previous move between pages`: *Próxima* calls with `next`, *Anterior* goes back to page 1 without a new cursor, and the text reads "Página 2 de 2".
  - `changing the filter goes back to page 1`.
  - `shows the empty state when nothing matches`: "Nenhuma questão com estes filtros." with *Limpar filtros*.
- [ ] **Step 2: Run** `npx vitest run src/pages/bank/QuestionList.test.tsx`. Expected: FAIL.
- [ ] **Step 3: Implement** the component, wire it into `Bank.tsx`, and add the styles in both CSS places.
- [ ] **Step 4: Run** `npm test && npm run lint && npm run typecheck`. Expected: PASS.
- [ ] **Step 5: Commit** `feat: list Banco questions page by page`.

### Task 3: Answer on the card

**Files:**
- Create:
  - `src/pages/bank/QuestionCard.tsx`, adapted from the old `src/pages/solve/QuestionCard.tsx`;
  - `src/pages/bank/QuestionCard.test.tsx`.
- Modify: `src/pages/Bank.tsx` (`renderCard`), the `option` and `explanation` CSS families if classes change (in both places).

**Interfaces:**
- Consumes:
  - `api.answerQuestion(questionId, choice) -> AnswerResult`;
  - `api.setQuestionFlag(questionId, flagged)` (part 1);
  - `QuestionCard` / `LastAnswer` (Task 1).
- Produces: `QuestionCard(props: { card: QuestionCard; number: number; onAnswered?: (result: AnswerResult) => void })`. The card's internal state is `"clean" | { marked: optionId } | { answered: AnswerResult }`, plus a local `Set` of eliminated options and the flag.

- [ ] **Step 1: Write the failing tests:**
  - `choosing only marks; Responder locks and reveals`: clicking option B shows no key. *Responder* calls `answerQuestion("q1","B")`. The card then shows "Você errou", the key letter and the explanation, and the options are disabled.
  - `the reveal of one card leaves the others clean`.
  - `the badge shows outcome and date, never the chosen option`:
    - A boolean card with `last = { outcome: "wrong", answeredAt: "2026-11-12T…" }` renders "Você errou em 12/11".
    - The rendered DOM contains neither "Certo" nor "Errado" outside the options themselves, and no option is marked.
  - `nothing about the key renders before answering`: render a card from a DTO; `container.textContent` lacks the explanation fixture text.
  - `eliminating strikes an option and is not saved`: no API call.
  - `flag toggles through setQuestionFlag`.
- [ ] **Step 2: Run** `npx vitest run src/pages/bank/QuestionCard.test.tsx`. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - Keep the old card's structure, the right-answer pop and `RichText`/`QuestionImage`.
  - Drop the attempt-only props (number of total, finishedAt, feedbackMode).
  - In the list, `Enter` while an option of this card is focused answers it.
- [ ] **Step 4: Run** the frontend checks. Expected: PASS.
- [ ] **Step 5: Run the `spoiler-auditor` agent**, then commit `feat: answer questions on the Banco card`.

### Task 4: Annul, re-check and explain on an answered card

**Files:**
- Create: `src/pages/bank/RecheckPanel.tsx` and `src/pages/bank/mergeExplanation.ts`, both adapted from the old `solve/` files.
- Modify: `src/pages/bank/QuestionCard.tsx` and its test.

**Interfaces:**
- Consumes (part 1, all keyed by `AnswerResult.id`):
  - `api.annulAnswer`, `api.unannulAnswer`;
  - `api.recheckAsk`, `api.recheckApply`, `api.recheckDismiss`;
  - `api.explainAsk`;
  - `api.aiRequestCancel`.
- Produces: the card swaps its `answered` state for the `AnswerResult` each action returns.

- [ ] **Step 1: Write the failing tests:**
  - `Anular calls annulAnswer and shows the annulled state; Restaurar undoes it`.
  - `Pedir revisão à IA shows the verdict and applying updates the key on this card`.
  - `Explicar appears only without an explanation and fills it in`.
  - `after a key change, loading the page again shows the card clean`: remount the list, and the card has no reveal.
- [ ] **Step 2: Run** the tests. Expected: FAIL.
- [ ] **Step 3: Implement**, reusing the old panel and the merge logic.
- [ ] **Step 4: Run** the frontend checks. Expected: PASS.
- [ ] **Step 5: Run the `spoiler-auditor` agent**, then commit `feat: annul, re-check and explain from the Banco card`.

### Task 5: Modo Foco and keyboard shortcuts

**Files:**
- Modify:
  - `src/focusMode.ts`: it now means "one question at a time" and also hides the sidebar, keeping today's behavior;
  - `src/pages/Bank.tsx` and `src/pages/bank/QuestionList.tsx`;
  - the shell CSS families if needed (both places).
- Create: `src/pages/bank/useCardShortcuts.ts`, adapted from the old `useResolverShortcuts.ts`, and `src/pages/bank/focus.test.tsx`.

**Interfaces:**
- Consumes: `QuestionList` and `QuestionCard` (Tasks 2–4).
- Produces:
  - A *Modo foco* toggle button in Banco (`aria-pressed`).
  - In Foco, `QuestionList` renders only `items[index]`, with *Anterior* and *Próxima* moving `index`. Past the last item it loads `next` and sets `index = 0`. Before the first item it pops back to the previous page and sets `index = 19`.
  - Leaving Foco scrolls the list to the card at `index`.
  - The focus state lives in the URL as `foco=1`, so a reload keeps it.
- **Shortcuts (my call):** they are active **only in Foco**:
  - `A`–`E`, or `C`/`E`, mark an option;
  - `Enter` answers;
  - `X` plus a letter eliminates;
  - `F` flags;
  - `←`/`→` move.

  In the list, only native focus and `Enter` on the focused card work. This avoids guessing which card a keypress is meant for.

- [ ] **Step 1: Write the failing tests** in `focus.test.tsx`:
  - `foco shows one question and moves with Próxima`.
  - `Próxima past the last item loads the next page`.
  - `leaving foco returns to the list at the same question`: the card at index 4 gets `scrollIntoView`.
  - `letter keys answer nothing in the list view`.
  - `in foco, B then Enter answers B`.
- [ ] **Step 2: Run** `npx vitest run src/pages/bank/focus.test.tsx`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the frontend checks. Expected: PASS.
- [ ] **Step 5: Commit** `feat: add Modo Foco to Banco`.

### Task 6: Entry points, spec and docs

**Files:**
- Modify:
  - `src/pages/Home.tsx` and the collection cards: they link to `bancoHref` (already done in part 1; check);
  - `src/pages/Performance.tsx` (*Treinar* links open Banco filtered by topic; keep them working);
  - `src/routes.tsx` (`/erros-e-revisoes` redirects to Banco with *Erradas*);
  - `docs/spec.md` (§3.1: Banco shows questions, never keys; §3.3 rewritten for list solving and Foco; §3.5 links);
  - `AGENTS.md` (layout table: `src/pages/bank/` holds the card, list and Foco);
  - `docs/design-system/README.md` if a new family was added.

- [ ] **Step 1: Write the failing test** in `src/App.test.tsx`: `/erros-e-revisoes opens Banco with Erradas checked`.
- [ ] **Step 2: Run** it. Expected: FAIL, if the redirect still points to the old preset.
- [ ] **Step 3: Fix the routes and links, then edit the docs.**
- [ ] **Step 4: Run** all checks. Expected: PASS.
- [ ] **Step 5: Commit** `docs: describe solving in Banco`.
