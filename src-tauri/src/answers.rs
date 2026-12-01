//! Standalone answers: the user answers a question on its own, and the key is revealed at once
//! (spec: `docs/superpowers/specs/2026-12-01-standalone-answers-design.md`).
//!
//! **No spoilers (AGENTS.md rule 1).** A question's key, explanation and references reach the
//! frontend only inside the [`Reveal`] of an [`AnswerResult`], which exists only for a question
//! the user has already answered.
//!
//! **Retroactive scoring.** An answer stores only the choice and its time. Key, explanation and
//! annulment are read from the current question, so corrections re-score every past answer.

mod scoring;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use ts_rs::TS;

use crate::bank::QuestionOption;
use crate::error::{AppError, AppResult};
use crate::ids::{AnswerId, QuestionId};

pub(crate) use scoring::{ANSWER_TIME_SQL, ANSWERED_RESPONSE_SQL, HIT_SQL, MISS_SQL};
pub use scoring::{Outcome, QuestionStatus, RESPONSE_TIME_SQL, Score, outcome};

/// Key, explanation and result of a revealed question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Reveal {
    pub answer_id: String,
    pub explanation: String,
    pub refs: Vec<String>,
    pub annulled: bool,
    pub outcome: Outcome,
    /// The blind check still disagreed with the key when this generated question was imported.
    pub disputed: bool,
}

/// One stored answer with its reveal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AnswerResult {
    pub id: AnswerId,
    pub question_id: QuestionId,
    pub choice: String,
    pub answered_at: String,
    pub reveal: Reveal,
}

/// Records an answer and reveals the question. Answering again adds another answer.
pub fn answer(
    conn: &Connection,
    question_id: &QuestionId,
    choice: &str,
    now: &str,
) -> AppResult<AnswerResult> {
    let options = question_options(conn, question_id)?;
    if !options.iter().any(|option| option.id == choice) {
        return Err(AppError::Invalid("Alternativa inválida.".into()));
    }
    ensure_not_in_open_exam(conn, question_id)?;
    let id: AnswerId = crate::ids::generate(&mut rand::rng());
    conn.execute(
        "INSERT INTO answers (id, question_id, choice, answered_at) VALUES (?1, ?2, ?3, ?4)",
        params![id, question_id, choice, now],
    )?;
    revealed(conn, &id)
}

/// A stored answer with the question's current key, explanation and result.
pub fn revealed(conn: &Connection, id: &AnswerId) -> AppResult<AnswerResult> {
    let row = conn
        .query_row(
            "SELECT r.question_id, r.choice, r.answered_at, q.answer_id, q.explanation, q.refs,
                    q.annulled, COALESCE(json_extract(q.provenance, '$.disputed'), 0)
             FROM answers r JOIN questions q ON q.id = r.question_id
             WHERE r.id = ?1",
            params![id],
            |row| {
                Ok((
                    row.get::<_, QuestionId>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, bool>(6)?,
                    row.get::<_, bool>(7)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::Invalid("Resposta não encontrada.".into()))?;
    let (question_id, choice, answered_at, key, explanation, refs, annulled, disputed) = row;
    let outcome = outcome(Some(&choice), &key, annulled.into());
    Ok(AnswerResult {
        id: id.clone(),
        question_id,
        choice,
        answered_at,
        reveal: Reveal {
            answer_id: key,
            explanation,
            refs: serde_json::from_str(&refs)?,
            annulled,
            outcome,
            disputed,
        },
    })
}

/// Removes the answered question from every score until it is restored.
pub fn annul(conn: &Connection, id: &AnswerId, now: &str) -> AppResult<AnswerResult> {
    set_annulled(conn, id, true, now)
}

/// Puts an annulled question back into every score.
pub fn restore(conn: &Connection, id: &AnswerId, now: &str) -> AppResult<AnswerResult> {
    set_annulled(conn, id, false, now)
}

/// Sets or clears a question's flag.
pub fn set_flag(conn: &Connection, question_id: &QuestionId, flagged: bool) -> AppResult<()> {
    let changed = conn.execute(
        "UPDATE questions SET flagged = ?2 WHERE id = ?1",
        params![question_id, flagged],
    )?;
    if changed == 0 {
        return Err(question_not_found());
    }
    Ok(())
}

/// Annulling is allowed only for a question the user has answered, so the answer must exist.
fn set_annulled(
    conn: &Connection,
    id: &AnswerId,
    annulled: bool,
    now: &str,
) -> AppResult<AnswerResult> {
    let answered = revealed(conn, id)?;
    ensure_not_in_open_exam(conn, &answered.question_id)?;
    conn.execute(
        "UPDATE questions SET annulled = ?2, updated_at = ?3 WHERE id = ?1",
        params![answered.question_id, annulled, now],
    )?;
    crate::learning::refresh_question(conn, &answered.question_id)?;
    revealed(conn, id)
}

fn ensure_not_in_open_exam(conn: &Connection, question_id: &QuestionId) -> AppResult<()> {
    if in_open_exam(conn, question_id)? {
        return Err(AppError::Invalid(
            "Esta questão está em um simulado em andamento. Responda por lá.".into(),
        ));
    }
    Ok(())
}

/// Whether an unfinished *Simulado* attempt holds the question: its key stays hidden until the
/// attempt ends (AGENTS.md rule 1).
fn in_open_exam(conn: &Connection, question_id: &QuestionId) -> AppResult<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (
             SELECT 1 FROM responses r JOIN attempts a ON a.id = r.attempt_id
             WHERE r.question_id = ?1 AND a.finished_at IS NULL AND a.feedback_mode = 'exam')",
        params![question_id],
        |row| row.get(0),
    )?)
}

fn question_options(conn: &Connection, id: &QuestionId) -> AppResult<Vec<QuestionOption>> {
    let json: String = conn
        .query_row(
            "SELECT options FROM questions WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(question_not_found)?;
    Ok(serde_json::from_str(&json)?)
}

fn question_not_found() -> AppError {
    AppError::Invalid("Questão não encontrada.".into())
}

#[cfg(test)]
mod tests;
