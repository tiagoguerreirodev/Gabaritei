# Standalone answers (no attempts, no reviews): design

Part 1 of 4 of the 2026-12-01 redesign. The others: [Banco solving](2026-12-01-banco-solving-design.md), [History and performance](2026-12-01-history-and-performance-design.md), [Pi agent](2026-12-01-pi-agent-design.md). Order: 1 → 2 → 3 → 4 (owner, 2026-12-01).

## Intent

The owner wants to solve questions the way QConcursos works: you see a question, you answer it, you get the result. There's no session to start and no choice between *Estudo* and *Simulado*. Every answer stands on its own. The owner will manage reviews themself, so the spaced-repetition machinery goes away. Performance stays.

## Goals

- An **answer** is a standalone record: question, chosen option, the time it was answered. Every answer is kept forever (AGENTS.md rule 4 still holds).
- A question can be answered again any number of times. Each new answer is a new record.
- Scores stay **derived from the current question state**, so key corrections and annulments still apply retroactively.
- Flagging is a mark on the **question**, not on an attempt.
- Existing data carries over (see Migration).

## Non-goals

- Spaced repetition, `review_state`, the *Revisão vencida* status, *Revisões de hoje* on Início, *Due first* ordering.
- Attempts, sessions, feedback modes, finishing, abandoning, *Refazer*, one active attempt per collection.
- Blank answers. Without an attempt to finish, there's no "blank" outcome.
- Persisting eliminated options. Elimination is UI state while answering (owner: "eliminar só vale enquanto responde").

## Anti-goals

- Any path that sends a question's key or explanation to the frontend before an answer to it has been recorded in this request (rule 1). Re-answering a question shows it **clean**, so the reveal for an earlier answer must not leak into the clean card.
- Losing any answer already given (rule 4).

## Data model (my call, for the builder to refine)

New migration (append-only; `0004_standalone_answers.sql` or the next free number):

- `answers (id TEXT PK, question_id TEXT NOT NULL REFERENCES questions, choice TEXT NOT NULL, answered_at TEXT NOT NULL)` STRICT, indexed by `(question_id, answered_at)` and by `answered_at`. Outcome (correct, wrong, annulled) is never stored; it's derived from `questions` at read time.
- `questions.flagged INTEGER NOT NULL DEFAULT 0 CHECK (flagged IN (0,1))`, or a separate `question_flags` table. The builder picks.
- `attempts`, `responses` and `review_state` are dropped after the data is copied.
- Options are **not shuffled** (my call: QConcursos doesn't, and a list view with per-card shuffling would make `choice` ids awkward). So no per-answer snapshot is needed. `choice` is the canonical option id.

### Migration of existing data (owner, 2026-12-01)

- Every `responses` row with a non-null `choice` becomes an `answers` row. This includes finished attempts, open *Estudo* attempts and **open *Simulado* choices that were never revealed** ("as questões que já foram feitas podem ser mantidas"). `answered_at` is the response's `answered_at`, falling back to the attempt's `finished_at`, then `started_at`.
- `choice` is copied unchanged: `responses.choice` already stores the canonical option id (shuffling only reorders the snapshot; see `attempts/scoring.rs`).
- Blank responses are dropped with their attempt. The questions stay.
- A response's `flagged = 1` sets the question's flag only if it comes from the question's most recently started attempt. That matches today's *Sinalizadas* meaning.
- Test the upgrade from schema version 3 with a synthetic fixture (open study, open exam, finished, blank, flagged).
- Test **restoring a version 3 backup** separately: restore checks the manifest version only and migrates on open, and this migration drops tables, so it needs its own test.

### Delivery (my call)

Parts 1–3 land as consecutive PRs with **no release between them**. Part 1 removes `/resolver` and the attempt-based History, and parts 2 and 3 replace them, so an intermediate build of `main` can lack a place to solve. No stopgap UI gets built.

## Backend changes

- `attempts/` is replaced by a small `answers` module:
  - `answer_question(conn, question_id, choice, now) -> Reveal` writes the answer and returns the reveal (correct/wrong/annulled, key, explanation, references).
  - `set_flag(conn, question_id, bool)`.
  - Scoring rules move here or into `metrics`, one home for scoring as today.
- **Reveal gating:**
  - The key and explanation are returned only by `answer_question` (and by History for questions that have an answer; see part 3).
  - Re-check, Explain and Annul require that the question has at least one answer.
- `learning` (reviews, error notebook as a separate structure) is removed. "Errors" become the Banco status *Erradas* (latest answer wrong).
- `metrics` reads `answers` instead of `responses` joined to finished attempts:
  - Topic strength uses the **latest answer per question**.
  - Trend uses all answers.
  - The feedback-mode filter is removed. The period filter comes in part 3.
- `metrics/first_steps`: "finish the first attempt" becomes "answer the first question".
- Collection cards: "latest finished attempt achievement" has no meaning anymore. My call: the card shows achievement over the collection's questions (latest answer per question) and how many it has answered. *Resolver*/*Continuar* are replaced by opening Banco filtered by the collection.
- CSV export follows the new answers shape.
- Backup and restore: schema-version checks follow the new migration (see the restore test above).

## Spec and docs updates (same PR)

- `docs/spec.md`: decisions 13, 16, 17, 19 and §3.3, §3.4, §3.5, §5 tables. Record the owner's 2026-12-01 decisions.
- `AGENTS.md`: glossary (drop *tentativa*, *modo Estudo/Simulado*, *revisões*), layout table (`attempts/`, `learning`).

## Left to the builder

- Exact table and module names, and whether flags live on `questions` or in their own table.
- How much of `attempts/` tests can be ported as `answers` tests.
- Whether `key_changes` re-scoring needs any change (it shouldn't, since scores are derived).
