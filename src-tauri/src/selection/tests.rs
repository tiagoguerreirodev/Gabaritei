use super::*;
use crate::attempts::{FeedbackMode, SourceKind};
use crate::bank::question::tests::multiple;
use crate::bank::{TopicPath, import_questions};
use crate::db::Database;
use StudyStatus::{Flagged, Unseen, Wrong};
use rusqlite::params;

const T1: &str = "2026-11-01T10:00:00.000Z";
const T2: &str = "2026-11-02T10:00:00.000Z";
const STEM: &str = "ENUNCIADO-";
const EXPLANATION: &str = "EXPLICACAO-SECRETA";

struct World {
    db: Database,
}

/// `(local id, topics)` where each topic is `(area, name)`.
fn world(questions: &[(&str, &[(&str, &str)])]) -> World {
    let db = Database::open_in_memory().unwrap();
    let inputs = questions
        .iter()
        .map(|(local, topics)| {
            let mut input = multiple(local, &format!("{STEM}{local}"), 0);
            input.explanation = EXPLANATION.into();
            input.topics = topics
                .iter()
                .map(|(area, name)| TopicPath::new(area, "Matéria", name))
                .collect();
            input
        })
        .collect();
    db.transaction(|tx| import_questions(tx, inputs, T1).map(|_| ()))
        .unwrap();
    World { db }
}

fn simple(locals: &[&str]) -> World {
    let questions: Vec<_> = locals
        .iter()
        .map(|l| (*l, &[("Direito", "A")][..]))
        .collect();
    world(&questions)
}

impl World {
    fn id(&self, local: &str) -> QuestionId {
        self.db
            .with(|c| {
                Ok(c.query_row(
                    "SELECT id FROM questions WHERE stem = ?1",
                    params![format!("{STEM}{local}")],
                    |r| r.get(0),
                )?)
            })
            .unwrap()
    }

    /// The stored option id for `"right"` or `"wrong"`; `None` for a blank.
    fn choice(&self, local: &str, kind: &str) -> Option<String> {
        let id = self.id(local);
        let (answer, options): (String, String) = self
            .db
            .with(|c| {
                Ok(c.query_row(
                    "SELECT answer_id, options FROM questions WHERE id = ?1",
                    params![id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            })
            .unwrap();
        let options: Vec<serde_json::Value> = serde_json::from_str(&options).unwrap();
        let other = options
            .iter()
            .map(|o| o["id"].as_str().unwrap().to_owned())
            .find(|o| *o != answer);
        match kind {
            "right" => Some(answer),
            "wrong" => other,
            _ => None,
        }
    }

    fn topic(&self, name: &str) -> TopicId {
        self.db
            .with(|c| {
                Ok(c.query_row(
                    "SELECT id FROM topics WHERE topic = ?1",
                    params![name],
                    |r| r.get(0),
                )?)
            })
            .unwrap()
    }

    fn annul(&self, local: &str) {
        let id = self.id(local);
        self.db
            .with(|c| {
                Ok(c.execute(
                    "UPDATE questions SET annulled = 1 WHERE id = ?1",
                    params![id],
                )?)
            })
            .unwrap();
    }

    /// A standalone answer to `local` at `at`; `kind` is `"right"` or `"wrong"`.
    fn answer(&self, local: &str, kind: &str, at: &str) {
        let (id, choice) = (self.id(local), self.choice(local, kind));
        self.db
            .with(|c| {
                Ok(c.execute(
                    "INSERT INTO answers (id, question_id, choice, answered_at)
                     VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3)",
                    params![id, choice, at],
                )?)
            })
            .unwrap();
    }

    fn flag(&self, local: &str) {
        let id = self.id(local);
        self.db
            .with(|c| {
                Ok(c.execute(
                    "UPDATE questions SET flagged = 1 WHERE id = ?1",
                    params![id],
                )?)
            })
            .unwrap();
    }

    /// An unfinished Simulado holding `local`, which also has a wrong standalone answer copy.
    fn open_exam_holding(&self, local: &str) {
        let id = self.id(local);
        self.db
            .transaction(|tx| {
                tx.execute(
                    "INSERT INTO attempts (id, source_kind, feedback_mode, started_at)
                     VALUES ('open', ?1, ?2, ?3)",
                    params![SourceKind::Collection, FeedbackMode::Exam, T1],
                )?;
                tx.execute(
                    "INSERT INTO responses (attempt_id, position, question_id, snapshot)
                     VALUES ('open', 0, ?1, '{}')",
                    params![id],
                )?;
                Ok(())
            })
            .unwrap();
    }

    fn collection(&self, id: &str, locals: &[&str]) {
        let ids: Vec<_> = locals.iter().map(|l| self.id(l)).collect();
        self.db
            .transaction(|tx| {
                tx.execute(
                    "INSERT INTO collections (id, title, kind, created_at)
                     VALUES (?1, 'Caderno', 'imported', ?2)",
                    params![id, T1],
                )?;
                for (position, question) in ids.iter().enumerate() {
                    tx.execute(
                        "INSERT INTO collection_items (collection_id, position, question_id)
                         VALUES (?1, ?2, ?3)",
                        params![id, position as i64, question],
                    )?;
                }
                Ok(())
            })
            .unwrap();
    }

    fn summary(&self, filter: &QuestionFilter) -> SelectionSummary {
        self.db.with(|c| summary(c, filter)).unwrap()
    }

    fn matching(&self, filter: &QuestionFilter) -> u32 {
        self.summary(filter).matching
    }
}

fn statuses(statuses: &[StudyStatus]) -> QuestionFilter {
    QuestionFilter {
        statuses: statuses.to_vec(),
        ..QuestionFilter::default()
    }
}

#[test]
fn an_empty_filter_matches_every_valid_question() {
    let world = simple(&["q1", "q2", "q3"]);
    world.annul("q3");

    assert_eq!(world.matching(&QuestionFilter::default()), 2);
}

#[test]
fn topics_combine_with_or() {
    let world = world(&[
        ("q1", &[("Direito", "A")]),
        ("q2", &[("Direito", "B")]),
        ("q3", &[("Direito", "C")]),
    ]);
    let filter = QuestionFilter {
        topic_ids: vec![world.topic("A"), world.topic("B")],
        ..QuestionFilter::default()
    };

    assert_eq!(world.matching(&filter), 2);
}

#[test]
fn a_question_under_two_topics_counts_once() {
    let world = world(&[("q1", &[("Direito", "A"), ("Direito", "B")])]);
    let filter = QuestionFilter {
        topic_ids: vec![world.topic("A"), world.topic("B")],
        ..QuestionFilter::default()
    };

    assert_eq!(world.matching(&filter), 1);
}

#[test]
fn statuses_combine_with_or_and_topics_with_and() {
    let world = world(&[
        ("wrong_a", &[("Direito", "A")]),
        ("unseen_a", &[("Direito", "A")]),
        ("wrong_b", &[("Direito", "B")]),
    ]);
    world.answer("wrong_a", "wrong", T1);
    world.answer("wrong_b", "wrong", T1);
    let in_a = |statuses: &[StudyStatus]| QuestionFilter {
        topic_ids: vec![world.topic("A")],
        statuses: statuses.to_vec(),
        ..QuestionFilter::default()
    };

    assert_eq!(world.matching(&in_a(&[Wrong, Unseen])), 2);
    assert_eq!(world.matching(&in_a(&[Wrong])), 1);
}

#[test]
fn wrong_means_the_latest_answer_is_wrong() {
    let world = simple(&["q1", "q2", "q3"]);
    world.answer("q1", "wrong", T1);
    world.answer("q1", "right", T2);
    world.answer("q2", "right", T1);
    world.answer("q2", "wrong", T2);
    world.answer("q3", "wrong", T1);

    let wrong = world
        .db
        .with(|c| load_candidates(c, &statuses(&[Wrong])))
        .unwrap()
        .into_iter()
        .filter(|c| c.has_status(&statuses(&[Wrong])))
        .count();

    assert_eq!(wrong, 2);
}

#[test]
fn never_means_no_answer() {
    let world = simple(&["q1", "q2"]);
    world.answer("q1", "right", T1);

    assert_eq!(world.matching(&statuses(&[Unseen])), 1);
}

#[test]
fn flagged_reads_the_question_flag() {
    let world = simple(&["q1", "q2"]);
    world.flag("q1");

    assert_eq!(world.matching(&statuses(&[Flagged])), 1);
}

#[test]
fn a_wrong_answer_to_a_question_in_an_open_exam_is_not_wrong_yet() {
    let world = simple(&["q1", "q2"]);
    world.answer("q1", "wrong", T1);
    world.answer("q2", "wrong", T1);
    world.open_exam_holding("q1");

    assert_eq!(world.matching(&statuses(&[Wrong])), 1);
}

#[test]
fn collection_limits_the_set() {
    let world = simple(&["q1", "q2", "q3"]);
    world.collection("c1", &["q1", "q2"]);

    let in_collection = QuestionFilter {
        collection_id: Some("c1".into()),
        ..QuestionFilter::default()
    };

    assert_eq!(world.matching(&in_collection), 2);
}

fn status_counts(summary: &SelectionSummary) -> Vec<(StudyStatus, u32)> {
    summary
        .by_status
        .iter()
        .map(|s| (s.status, s.questions))
        .collect()
}

#[test]
fn status_counts_ignore_the_status_filter() {
    let world = simple(&["q1", "q2", "q3"]);
    world.answer("q1", "wrong", T1);
    world.answer("q2", "right", T1);

    let summary = world.summary(&statuses(&[Wrong]));

    assert_eq!(summary.matching, 1);
    assert_eq!(
        status_counts(&summary),
        [(Unseen, 1), (Wrong, 1), (Flagged, 0)]
    );
}

#[test]
fn topic_counts_ignore_the_topic_filter() {
    let world = world(&[
        ("q1", &[("Direito", "A")]),
        ("q2", &[("Direito", "A")]),
        ("q3", &[("Direito", "B")]),
    ]);
    let (a, b) = (world.topic("A"), world.topic("B"));
    let filter = QuestionFilter {
        topic_ids: vec![a],
        ..QuestionFilter::default()
    };

    let summary = world.summary(&filter);

    assert_eq!(
        summary.by_topic,
        [
            TopicCount {
                topic_id: a,
                questions: 2
            },
            TopicCount {
                topic_id: b,
                questions: 1
            },
        ]
    );
}

#[test]
fn area_and_matter_choices_count_a_multi_topic_question_once() {
    let world = world(&[
        ("q1", &[("Direito", "A"), ("Direito", "B")]),
        ("q2", &[("Direito", "B")]),
    ]);
    let filter = QuestionFilter {
        topic_ids: vec![world.topic("A")],
        ..QuestionFilter::default()
    };

    let summary = world.summary(&filter);

    assert_eq!(
        summary.area_choices,
        [AreaCount {
            area: "Direito".into(),
            questions: 2
        }]
    );
    assert_eq!(
        summary.matter_choices,
        [MatterCount {
            area: "Direito".into(),
            matter: "Matéria".into(),
            questions: 2
        }]
    );
}

#[test]
fn areas_follow_the_whole_filter_in_portuguese_order() {
    let world = world(&[
        ("q1", &[("Português", "A")]),
        ("q2", &[("Ética", "B")]),
        ("q3", &[("Direito", "C")]),
    ]);
    let filter = QuestionFilter {
        topic_ids: vec![world.topic("A"), world.topic("B")],
        ..QuestionFilter::default()
    };

    let areas: Vec<_> = world
        .summary(&filter)
        .by_area
        .into_iter()
        .map(|a| a.area)
        .collect();

    assert_eq!(areas, ["Ética", "Português"]);
}

#[test]
fn the_summary_has_no_question_text() {
    let world = simple(&["q1"]);

    let json = serde_json::to_string(&world.summary(&QuestionFilter::default())).unwrap();

    for secret in [STEM, EXPLANATION, "Alfa", "Beta"] {
        assert!(!json.contains(secret), "{secret} leaked into {json}");
    }
}
