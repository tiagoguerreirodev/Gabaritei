# History of answered questions and a period filter on performance: design

Part 3 of 4 of the 2026-12-01 redesign. Depends on [standalone answers](2026-12-01-standalone-answers-design.md) and reuses the Banco filter from [Banco solving](2026-12-01-banco-solving-design.md).

## Intent

Without attempts, Histórico becomes the list of questions the owner has answered, narrowed by the same filter as Banco (collections count as a filter). Since every answer now stands alone, Desempenho can be cut by time.

## Histórico (owner-approved, 2026-12-01)

- **Lazy loading:** nothing loads until the tab is opened. It then shows the **20 most recent answers**, newest first, with *Carregar mais* adding 20 more.
- **Filters:** the Banco filter (topics, collection, statuses), the same component and URL shape. Changing the filter reloads from the first 20.
- **Each line** (my proposal, accepted) shows:
  - the topic;
  - the start of the stem;
  - the outcome, scored against the **current** key: right, wrong or annulled;
  - when it was answered.
- **Opening a line** shows the question already revealed: the option chosen in that answer, the key, the explanation and the references. This is not a spoiler, because the question was answered.
- One line per **answer** (owner, 2026-12-01): a question answered three times appears three times.
- **Removed:** the source and mode filters, the open-attempt section, *Abrir* and *Refazer*.

### Anti-goals

- Revealing anything for a question with no answer. The History detail command checks that the answer exists.
- Loading the whole history up front.

## Desempenho

- Everything stays as today, plus a **period filter**: *1 dia*, *7 dias*, *1 mês*, *1 ano*, *Todo o período* (owner). The default is *Todo o período* (my call).
- The period limits which answers count, by `answered_at`:
  - Topic strength uses the latest answer per question **within the period**.
  - The trend and the topic mini trends use the answers in the period.
- The **feedback-mode filter is removed**. The contest and board filters stay.
- "1 mês" means the last 30 days and "1 ano" the last 365 days, measured from `now` passed in from the command (my call; this avoids calendar edge cases).
- CSV export respects the current filters, including the period (my call).

## Backend

- `history(conn, filter, before_cursor, limit) -> { items, next_cursor }`. Use keyset pagination on `(answered_at, id)`, so *Carregar mais* stays stable while new answers arrive.
- `history_answer(conn, answer_id) -> RevealedQuestion`.
- `metrics` query structs gain `since: Option<String>`, computed in the command from the period enum and `clock::now()`.

## Spec updates (same PR)

- §3.4: filters.
- Histórico: §3.3 or a new subsection.
