use super::*;
use crate::bank::question::tests::multiple;
use crate::bank::{QuestionOption, import_questions};
use crate::db::Database;
use rusqlite::params;

const T0: &str = "2026-12-01T10:00:00.000Z";
const T1: &str = "2026-12-01T10:05:00.000Z";

/// One multiple-choice question whose key is option `o0`.
fn bank() -> (Database, QuestionId) {
    let db = Database::open_in_memory().unwrap();
    let mut input = multiple("q1", "Primeira", 0);
    input.explanation = "EXPLICACAO".into();
    input.refs = vec!["REF".into()];
    let id = db
        .transaction(|tx| {
            let outcome = import_questions(tx, vec![input], T0)?;
            Ok(outcome.ids_by_local_id["q1"].clone())
        })
        .unwrap();
    (db, id)
}

/// The question's key and one wrong option, as stored (option ids are hashes of their text).
fn key_and_wrong(db: &Database, id: &QuestionId) -> (String, String) {
    db.with(|c| {
        let (key, options): (String, String) = c.query_row(
            "SELECT answer_id, options FROM questions WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let options: Vec<QuestionOption> = serde_json::from_str(&options)?;
        let wrong = options.into_iter().find(|o| o.id != key).unwrap().id;
        Ok((key, wrong))
    })
    .unwrap()
}

fn answer_count(db: &Database) -> i64 {
    db.with(|c| Ok(c.query_row("SELECT COUNT(*) FROM answers", [], |r| r.get(0))?))
        .unwrap()
}

#[test]
fn answer_stores_a_row_and_reveals_the_key() {
    let (db, q) = bank();
    let (key, wrong) = key_and_wrong(&db, &q);
    let result = db.with(|c| answer(c, &q, &wrong, T0)).unwrap();
    assert_eq!(result.choice, wrong);
    assert_eq!(result.answered_at, T0);
    assert_eq!(result.question_id, q);
    assert_eq!(
        result.reveal,
        Reveal {
            answer_id: key,
            explanation: "EXPLICACAO".into(),
            refs: vec!["REF".into()],
            annulled: false,
            outcome: Outcome::Wrong,
            disputed: false,
        }
    );
    assert_eq!(answer_count(&db), 1);
}

#[test]
fn answering_twice_keeps_both_answers() {
    let (db, q) = bank();
    let (key, wrong) = key_and_wrong(&db, &q);
    let first = db.with(|c| answer(c, &q, &wrong, T0)).unwrap();
    let second = db.with(|c| answer(c, &q, &key, T1)).unwrap();
    assert_ne!(first.id, second.id);
    assert_eq!(second.reveal.outcome, Outcome::Correct);
    assert_eq!(answer_count(&db), 2);
}

#[test]
fn answer_refuses_an_option_the_question_does_not_have() {
    let (db, q) = bank();
    let error = db.with(|c| answer(c, &q, "Z", T0)).unwrap_err();
    assert_eq!(error.to_string(), "Alternativa inválida.");
    assert_eq!(answer_count(&db), 0);
}

#[test]
fn answer_refuses_an_unknown_question() {
    let (db, _) = bank();
    let error = db
        .with(|c| answer(c, &QuestionId::from("nope"), "x", T0))
        .unwrap_err();
    assert_eq!(error.to_string(), "Questão não encontrada.");
}

#[test]
fn revealed_refuses_an_unknown_answer() {
    let (db, _) = bank();
    let error = db
        .with(|c| revealed(c, &AnswerId::from("nope")))
        .unwrap_err();
    assert_eq!(error.to_string(), "Resposta não encontrada.");
}

#[test]
fn revealed_returns_the_stored_answer_with_its_key() {
    let (db, q) = bank();
    let (_, wrong) = key_and_wrong(&db, &q);
    let stored = db.with(|c| answer(c, &q, &wrong, T0)).unwrap();
    assert_eq!(db.with(|c| revealed(c, &stored.id)).unwrap(), stored);
}

#[test]
fn set_flag_toggles_the_question_flag() {
    let (db, q) = bank();
    let flagged = || {
        db.with(|c| {
            Ok(
                c.query_row("SELECT flagged FROM questions WHERE id = ?1", [&q], |r| {
                    r.get::<_, bool>(0)
                })?,
            )
        })
        .unwrap()
    };
    db.with(|c| set_flag(c, &q, true)).unwrap();
    assert!(flagged());
    db.with(|c| set_flag(c, &q, false)).unwrap();
    assert!(!flagged());
}

#[test]
fn set_flag_refuses_an_unknown_question() {
    let (db, _) = bank();
    let error = db
        .with(|c| set_flag(c, &QuestionId::from("nope"), true))
        .unwrap_err();
    assert_eq!(error.to_string(), "Questão não encontrada.");
}

/// Puts the question in an attempt in the given mode, unfinished unless `finished_at` is set.
fn put_in_attempt(db: &Database, q: &QuestionId, mode: &str, finished_at: Option<&str>) {
    db.with(|c| {
        c.execute(
            "INSERT INTO attempts (id, source_kind, feedback_mode, started_at, finished_at)
             VALUES ('a1', 'collection', ?1, ?2, ?3)",
            params![mode, T0, finished_at],
        )?;
        c.execute(
            "INSERT INTO responses (attempt_id, position, question_id, snapshot)
             VALUES ('a1', 0, ?1, '{}')",
            params![q],
        )?;
        Ok(())
    })
    .unwrap();
}

#[test]
fn answer_refuses_a_question_held_by_an_open_exam() {
    let (db, q) = bank();
    put_in_attempt(&db, &q, "exam", None);
    let (_, wrong) = key_and_wrong(&db, &q);
    let error = db.with(|c| answer(c, &q, &wrong, T0)).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Esta questão está em um simulado em andamento. Responda por lá."
    );
    assert_eq!(answer_count(&db), 0);
}

#[test]
fn answer_accepts_a_question_from_a_finished_exam() {
    let (db, q) = bank();
    put_in_attempt(&db, &q, "exam", Some(T1));
    let (_, wrong) = key_and_wrong(&db, &q);
    assert!(db.with(|c| answer(c, &q, &wrong, T1)).is_ok());
}

fn question_annulled(db: &Database, q: &QuestionId) -> bool {
    db.with(|c| {
        Ok(
            c.query_row("SELECT annulled FROM questions WHERE id = ?1", [q], |r| {
                r.get(0)
            })?,
        )
    })
    .unwrap()
}

#[test]
fn annul_through_an_answer_marks_the_question_and_rescores() {
    let (db, q) = bank();
    let (_, wrong) = key_and_wrong(&db, &q);
    let stored = db.with(|c| answer(c, &q, &wrong, T0)).unwrap();

    let annulled = db.with(|c| annul(c, &stored.id, T1)).unwrap();
    assert!(question_annulled(&db, &q));
    assert!(annulled.reveal.annulled);
    assert_eq!(annulled.reveal.outcome, Outcome::Annulled);

    let restored = db.with(|c| restore(c, &stored.id, T1)).unwrap();
    assert!(!question_annulled(&db, &q));
    assert!(!restored.reveal.annulled);
    assert_eq!(restored.reveal.outcome, Outcome::Wrong);
}

#[test]
fn annul_refuses_an_unknown_answer() {
    let (db, q) = bank();
    let error = db
        .with(|c| annul(c, &AnswerId::from("nope"), T1))
        .unwrap_err();
    assert_eq!(error.to_string(), "Resposta não encontrada.");
    assert!(!question_annulled(&db, &q));
}

#[test]
fn restore_refuses_an_unknown_answer() {
    let (db, q) = bank();
    db.with(|c| {
        c.execute("UPDATE questions SET annulled = 1 WHERE id = ?1", [&q])?;
        Ok(())
    })
    .unwrap();
    let error = db
        .with(|c| restore(c, &AnswerId::from("nope"), T1))
        .unwrap_err();
    assert_eq!(error.to_string(), "Resposta não encontrada.");
    assert!(question_annulled(&db, &q));
}

#[test]
fn annul_refuses_a_question_held_by_an_open_exam() {
    let (db, q) = bank();
    let (_, wrong) = key_and_wrong(&db, &q);
    let stored = db.with(|c| answer(c, &q, &wrong, T0)).unwrap();
    put_in_attempt(&db, &q, "exam", None);
    let error = db.with(|c| annul(c, &stored.id, T1)).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Esta questão está em um simulado em andamento. Responda por lá."
    );
    assert!(!question_annulled(&db, &q));
}
