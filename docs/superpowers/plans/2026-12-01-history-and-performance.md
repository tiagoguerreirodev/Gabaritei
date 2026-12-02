# History and Performance Period Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Histórico lists answered questions (one line per answer), filtered like Banco and loaded 20 at a time on demand. Desempenho gains a period filter.

**Architecture:**
- **History:** a keyset-paged `history` query over `answers`, newest first. It reuses Banco's filter facts and a detail command that returns the question plus the revealed answer. The frontend reuses the Banco filter panel (extracted into a shared component) and the Banco `QuestionCard` in its answered state.
- **Period filter:** `metrics` takes a `since` bound computed in the command from a `Period` enum and `clock::now()`.

**Tech Stack:** Rust (rusqlite, ts-rs), Solid 1.9, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-01-history-and-performance-design.md`. It builds on:
- part 1 (`answers`, `AnswerResult`; Kanzo gabaritei#70–#79);
- part 2 (`selection::page::QuestionCard`, `src/pages/bank/QuestionCard.tsx`; gabaritei#80–#86).

## Global Constraints

- **History lines:** one line **per answer**, newest first (`answered_at DESC, id DESC`). Nothing loads until Histórico is opened. Show the first **20**, and *Carregar mais* adds 20.
- **History filter:** Banco's filter (topics, collection, statuses), with the same URL keys as Banco (`assuntos`, `status`, `caderno`). Changing it reloads from the first 20.
  - The question set **includes annulled questions** (my call): an annulled answer stays in the history with the outcome *Anulada*.
  - A status matches the question's **current** state (e.g. *Erradas* = the latest answer is wrong), as in Banco.
- **Detail:** opening a line shows the question revealed: the chosen option, key, explanation and references. A detail is served only for an existing `AnswerId` (rule 1).
- **Period:** *1 dia*, *7 dias*, *1 mês* (30 days), *1 ano* (365 days) and *Todo o período* (default). The bound is `now − N days`, compared with `answered_at`, and `now` comes from `clock::now()` in the command.
  - Topic strength uses the latest answer per question **within** the period.
  - The trend and the per-topic mini trends use answers within the period.
  - CSV export follows the period.
- **Desempenho filters:** contest and board stay. The mode filter is already gone (part 1).
- **CSS:** new classes go into both `docs/design-system/components/bundle.css` and `src/styles/ds/history.css` (or another family), or `dsDrift.test.ts` fails.
- **Text:** UI is pt-BR, code is English. Each task ends green on all checks; commit the regenerated bindings.
- **Review:** run the `spoiler-auditor` agent on Task 1.

## Review Focus

1. **New answers arrive while Histórico is open, then *Carregar mais*:** no line repeats and none is skipped (keyset). Test in Task 1.
2. **A history detail for an annulled question** shows it as annulled with the key. Test in Task 1.
3. **Period *1 dia* with no answers in the last 24 hours** shows Desempenho's empty state, not zeros dressed up as data. Test in Task 5.
4. **An answer exactly on the boundary** (`answered_at == since`) counts as inside the period. Test in Task 4.
5. **Histórico opened from a Banco URL** (same keys) shows the same filter checked. Test in Task 3.

---

### Task 1: History query and detail (backend)

**Files:**
- Create: `src-tauri/src/answers/history.rs` and its tests.
- Modify: `src-tauri/src/selection.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`, `src/api.ts`.

**Interfaces:**
- Consumes:
  - `answers::revealed(conn, &AnswerId) -> AppResult<AnswerResult>` (part 1);
  - `selection::page::QuestionCard` (part 2);
  - the selection filter facts.
- Produces:

```rust
// selection.rs: question ids matching a filter, annulled included (History needs them)
pub(crate) fn matching_ids_with_annulled(conn: &Connection, filter: &QuestionFilter)
    -> AppResult<Vec<QuestionId>>;

// answers/history.rs (TS-exported, camelCase)
pub struct HistoryLine {
    pub answer_id: AnswerId,
    pub question_id: QuestionId,
    pub topic: String,        // first topic path as "Matéria › Assunto"
    pub stem_start: String,   // the stem's first 140 characters, cut on a word boundary, plus "…"
    pub outcome: Outcome,     // current key; Correct | Wrong | Annulled
    pub answered_at: String,
}
pub struct HistoryCursor { pub answered_at: String, pub id: AnswerId }
pub struct HistoryPage { pub items: Vec<HistoryLine>, pub next: Option<HistoryCursor> }
pub const HISTORY_PAGE: u32 = 20;
pub fn history(conn: &Connection, filter: &QuestionFilter, before: Option<&HistoryCursor>)
    -> AppResult<HistoryPage>;

pub struct HistoryDetail { pub card: QuestionCard, pub answer: AnswerResult }
pub fn history_detail(conn: &Connection, id: &AnswerId) -> AppResult<HistoryDetail>;
```

- Commands: `answer_history(filter, before)` and `answer_history_detail(answer_id)`. In `api.ts`: `answerHistory` and `answerHistoryDetail`.
- Build `QuestionCard` for one id with a helper extracted from `selection/page.rs` (e.g. `page::card(conn, &QuestionId)`), not by copying it.

- [ ] **Step 1: Write the failing tests:**
  - `history_lists_one_line_per_answer_newest_first`: q1 answered at T0 and T2, and q2 at T1, give `[q1@T2, q2@T1, q1@T0]`.
  - `history_pages_by_twenty_without_repeats_when_new_answers_arrive`:
    1. Start with 25 answers and load page 1.
    2. Insert 3 newer answers.
    3. The page before the cursor gives the remaining 5, with none repeated.
  - `history_filter_by_collection_and_status`.
  - `history_keeps_annulled_questions`: the line's outcome is `Annulled`.
  - `history_detail_refuses_an_unknown_answer`: returns `"Resposta não encontrada."`.
  - `history_detail_reveals_the_answer_given`: `answer.choice == "B"`, and `reveal` carries the key.
  - `stem_start_cuts_on_a_word_boundary`.
- [ ] **Step 2: Run** `cargo test --manifest-path src-tauri/Cargo.toml answers::history`. Expected: FAIL.
- [ ] **Step 3: Implement.** Use one query with a join to `questions` and the first `question_topics` row; no N+1. Add the commands and `api.ts` functions.
- [ ] **Step 4: Run** the full checks. Expected: PASS.
- [ ] **Step 5: Run the `spoiler-auditor` agent**, then commit `feat: page the answer history`.

### Task 2: Shared filter panel

**Files:**
- Create: `src/components/QuestionFilterPanel.tsx` and its test.
- Modify: `src/pages/Bank.tsx`. Move the `<form class="card filter-panel">` block into the component (TopicFilter, StatusFilter, SourceFilter and *Limpar filtros*).

**Interfaces:**
- Produces: `QuestionFilterPanel(props: { tree: TopicsTree; counts?: SelectionSummary; filter: QuestionFilter; onChange: (filter: QuestionFilter) => void })`. Without `counts`, it hides the numbers. History has no counts.

- [ ] **Step 1: Write the failing test:** `renders without counts and reports changes`.
- [ ] **Step 2: Run** it. Expected: FAIL.
- [ ] **Step 3: Extract** the component. Banco behaves as before; its existing tests must pass unchanged.
- [ ] **Step 4: Run** the frontend checks. Expected: PASS.
- [ ] **Step 5: Commit** `refactor: share the question filter panel`.

### Task 3: Histórico page

**Files:**
- Create: `src/pages/History.tsx` and `src/pages/History.test.tsx`.
- Modify: `src/routes.tsx` (add back `/historico`, menu `main`, label *Histórico*, component loaded with Solid `lazy()`), `src/pages/bank/QuestionCard.tsx` (an optional `initial?: AnswerResult` prop starts the card in its answered state), the CSS (`history` family, both places).

**Interfaces:**
- Consumes:
  - `api.answerHistory`, `api.answerHistoryDetail` (Task 1);
  - `QuestionFilterPanel` (Task 2);
  - `parseBanco` / `bancoSearch` from `src/pages/bank/filterUrl.ts`;
  - `QuestionCard` (part 2).
- Produces:
  - The page shows the filter panel, then the lines, then *Carregar mais* (hidden when `next` is null).
  - Each line shows the topic, `stem_start`, the outcome (*Acertou*, *Errou*, *Anulada*) and `formatDateTime(answered_at)`.
  - Clicking a line expands it in place into `QuestionCard` with `initial = detail.answer`, so annul, re-check and explain work there too.
  - Empty states:
    - no answers at all: "Nenhuma questão respondida ainda." with a link to Banco;
    - nothing matches the filter: "Nenhuma resposta com estes filtros."

- [ ] **Step 1: Write the failing tests:**
  - `loads nothing until opened, then the 20 latest`: `answerHistory` is called once on mount with the empty filter and `null`.
  - `Carregar mais appends the next 20`.
  - `changing the filter reloads from the start`.
  - `uses Banco's URL keys`: opening `#/historico?status=wrong` checks *Erradas*.
  - `opening a line shows the revealed question`.
- [ ] **Step 2: Run** `npx vitest run src/pages/History.test.tsx`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the frontend checks. Expected: PASS.
- [ ] **Step 5: Commit** `feat: list answered questions in Histórico`.

### Task 4: Period bound in metrics (backend)

**Files:**
- Modify: `src-tauri/src/metrics.rs`, `src-tauri/src/metrics/csv.rs`, `src-tauri/src/metrics/tests.rs`, `src-tauri/src/commands.rs` (`performance`, `export_performance_csv`).

**Interfaces:**
- Produces:

```rust
#[derive(Default, Deserialize, TS)] #[serde(rename_all = "camelCase")]
pub enum Period { Day, Week, Month, Year, #[default] All }
impl Period {
    /// RFC 3339 lower bound for `answered_at`, or None for All. Day=1, Week=7, Month=30, Year=365 days.
    pub fn since(self, now: &str) -> AppResult<Option<String>>;
}
// PerformanceQuery gains `pub period: Period` (default All)
pub fn performance(conn: &Connection, query: &PerformanceQuery, now: &str) -> AppResult<Performance>;
```

  The bound is `answered_at >= since`. It applies to strength (latest answer *within* the period), the trend, the mini trends and the CSV export.

- [ ] **Step 1: Write the failing tests:**
  - `period_since_counts_days_back_from_now`: `Week.since("2026-12-08T12:00:00Z") == Some("2026-12-01T12:00:00Z")`, and `All` gives `None`.
  - `an_answer_on_the_boundary_is_inside`.
  - `strength_uses_the_latest_answer_inside_the_period`: q1 wrong 10 days ago and right 2 days ago, q2 wrong 10 days ago. With Week, q1 counts right and q2 is not answered. With All, q1 counts right and q2 counts wrong.
  - `a_period_without_answers_gives_no_strength`: Day, with nothing in the last 24 h, gives no answered questions.
  - `trend_keeps_only_weeks_inside_the_period`.
- [ ] **Step 2: Run** `cargo test --manifest-path src-tauri/Cargo.toml metrics`. Expected: FAIL.
- [ ] **Step 3: Implement.** Add one `AND (:since IS NULL OR r.answered_at >= :since)` to the shared answer predicate. The commands pass `clock::now()`.
- [ ] **Step 4: Run** the full checks. Expected: PASS.
- [ ] **Step 5: Commit** `feat: bound performance by a period`.

### Task 5: Period filter on Desempenho

**Files:**
- Modify: `src/pages/Performance.tsx` and its test, `src/labels.ts` (`periodLabels`).

**Interfaces:**
- Consumes: `Period` and `PerformanceQuery.period` (Task 4).
- Produces: a *Período* select next to contest and board, with the options *Todo o período* (default), *1 dia*, *7 dias*, *1 mês* and *1 ano*. It counts as an active filter for *Limpar filtros* and is passed to `exportPerformanceCsv`.

- [ ] **Step 1: Write the failing tests:**
  - `choosing 7 dias reloads with period week`.
  - `the period goes into the CSV export`.
  - `a period with no answers shows the empty state`.
- [ ] **Step 2: Run** `npx vitest run src/pages/Performance.test.tsx`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the frontend checks. Expected: PASS.
- [ ] **Step 5: Commit** `feat: filter Desempenho by period`.

### Task 6: Spec and docs

**Files:**
- Modify: `docs/spec.md` (§3.4: filters contest, board and period; a Histórico subsection), `AGENTS.md` (layout row for `src/pages/History.tsx`; `answers/history.rs`).

- [ ] **Step 1: Edit** both files and record the decisions as "owner, 2026-12-01".
- [ ] **Step 2: Run** `npm run lint`. Expected: PASS.
- [ ] **Step 3: Commit** `docs: describe the answer history and the period filter`.
