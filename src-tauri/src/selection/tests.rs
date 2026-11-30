use super::*;
use crate::attempts::{FeedbackMode, SourceKind};
use crate::bank::question::tests::multiple;
use crate::bank::{TopicPath, import_questions};
use crate::db::Database;
use StudyStatus::{Blank, Due, Flagged, Unseen, Wrong};
use rusqlite::params;
use std::collections::HashSet;

const NOW: &str = "2026-11-10T10:00:00.000Z";
const TOMORROW: &str = "2026-11-11T10:00:00.000Z";
const T1: &str = "2026-11-01T10:00:00.000Z";
const T2: &str = "2026-11-02T10:00:00.000Z";
const T3: &str = "2026-11-03T10:00:00.000Z";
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

    /// An attempt with `(local, choice, flagged)` responses, answered at `at`. `choice` is
    /// `"right"`, `"wrong"` or `"blank"`.
    fn attempt(&self, id: &str, at: &str, finished: bool, responses: &[(&str, &str, bool)]) {
        let rows: Vec<_> = responses
            .iter()
            .map(|(local, choice, flagged)| (self.id(local), self.choice(local, choice), *flagged))
            .collect();
        self.db
            .transaction(|tx| {
                tx.execute(
                    "INSERT INTO attempts (id, source_kind, feedback_mode, started_at, finished_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![id, SourceKind::Collection, FeedbackMode::Exam, at, finished.then_some(at)],
                )?;
                for (position, (question, choice, flagged)) in rows.iter().enumerate() {
                    tx.execute(
                        "INSERT INTO responses
                           (attempt_id, position, question_id, snapshot, choice, flagged, answered_at)
                         VALUES (?1, ?2, ?3, '{}', ?4, ?5, ?6)",
                        params![id, position as i64, question, choice, flagged, choice.as_ref().map(|_| at)],
                    )?;
                }
                Ok(())
            })
            .unwrap();
    }

    fn review_due(&self, local: &str, due_at: &str) {
        let id = self.id(local);
        self.db
            .with(|c| {
                Ok(c.execute(
                    "INSERT INTO review_state (question_id, due_at, state) VALUES (?1, ?2, '{}')",
                    params![id, due_at],
                )?)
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
        self.summary_at(filter, NOW)
    }

    fn summary_at(&self, filter: &QuestionFilter, now: &str) -> SelectionSummary {
        self.db.with(|c| summary(c, filter, now)).unwrap()
    }

    fn matching(&self, filter: &QuestionFilter) -> u32 {
        self.summary(filter).matching
    }

    /// The first page of twenty, seed 1.
    fn pick(&self, filter: &QuestionFilter, order: SessionOrder) -> AppResult<Vec<QuestionId>> {
        self.pick_page(filter, order, 1, PageSize::Twenty, 1)
    }

    fn pick_page(
        &self,
        filter: &QuestionFilter,
        order: SessionOrder,
        page: u32,
        per_page: PageSize,
        seed: u32,
    ) -> AppResult<Vec<QuestionId>> {
        let request = PageRequest {
            page,
            per_page,
            seed,
        };
        self.db.with(|c| pick(c, filter, order, request, NOW))
    }

    fn ids(&self, locals: &[&str]) -> Vec<QuestionId> {
        locals.iter().map(|l| self.id(l)).collect()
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
    world.attempt(
        "a1",
        T1,
        true,
        &[("wrong_a", "wrong", false), ("wrong_b", "wrong", false)],
    );
    let in_a = |statuses: &[StudyStatus]| QuestionFilter {
        topic_ids: vec![world.topic("A")],
        statuses: statuses.to_vec(),
        ..QuestionFilter::default()
    };

    assert_eq!(world.matching(&in_a(&[Wrong, Unseen])), 2);
    assert_eq!(world.matching(&in_a(&[Wrong])), 1);
}

#[test]
fn a_later_blank_keeps_an_earlier_wrong_answer_wrong() {
    let world = simple(&["q1"]);
    world.attempt("a1", T1, true, &[("q1", "wrong", false)]);
    world.attempt("a2", T2, true, &[("q1", "blank", false)]);

    assert_eq!(world.matching(&statuses(&[Wrong])), 1);
    assert_eq!(world.matching(&statuses(&[Blank])), 0);
}

#[test]
fn due_uses_now() {
    let world = simple(&["q1"]);
    world.review_due("q1", "2026-11-10T20:00:00.000Z");

    assert_eq!(world.summary_at(&statuses(&[Due]), NOW).matching, 0);
    assert_eq!(world.summary_at(&statuses(&[Due]), TOMORROW).matching, 1);
}

#[test]
fn flagged_reads_the_latest_attempt() {
    let world = simple(&["q1", "q2"]);
    world.attempt(
        "a1",
        T1,
        true,
        &[("q1", "right", true), ("q2", "right", true)],
    );
    world.attempt("a2", T2, true, &[("q1", "right", false)]);

    assert_eq!(world.matching(&statuses(&[Flagged])), 1);
}

#[test]
fn collection_and_attempt_limit_the_set() {
    let world = simple(&["q1", "q2", "q3"]);
    world.collection("c1", &["q1", "q2"]);
    world.attempt("a1", T1, true, &[("q3", "right", false)]);

    let in_collection = QuestionFilter {
        collection_id: Some("c1".into()),
        ..QuestionFilter::default()
    };
    let in_attempt = QuestionFilter {
        attempt_id: Some("a1".into()),
        ..QuestionFilter::default()
    };

    assert_eq!(world.matching(&in_collection), 2);
    assert_eq!(world.matching(&in_attempt), 1);
}

#[test]
fn counts_held_questions_separately() {
    let world = simple(&["q1", "q2"]);
    world.attempt("open", T1, false, &[("q1", "blank", false)]);

    let summary = world.summary(&QuestionFilter::default());

    assert_eq!((summary.matching, summary.in_open_attempt), (2, 1));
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
    world.attempt(
        "a1",
        T1,
        true,
        &[("q1", "wrong", false), ("q2", "blank", false)],
    );

    let summary = world.summary(&statuses(&[Wrong]));

    assert_eq!(summary.matching, 1);
    assert_eq!(
        status_counts(&summary),
        [(Unseen, 2), (Wrong, 1), (Blank, 1), (Due, 0), (Flagged, 0)]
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
fn orders_follow_the_statuses() {
    use SessionOrder::*;

    assert_eq!(SessionOrder::allowed_for(&[]), [UnseenFirst, Random]);
    assert_eq!(
        SessionOrder::allowed_for(&[Due]),
        [UnseenFirst, Random, DueFirst]
    );
    assert_eq!(
        SessionOrder::allowed_for(&[Blank]),
        [UnseenFirst, Random, RecentErrorsFirst]
    );
}

#[test]
fn the_summary_has_no_question_text() {
    let world = simple(&["q1"]);

    let json = serde_json::to_string(&world.summary(&QuestionFilter::default())).unwrap();

    for secret in [STEM, EXPLANATION, "Alfa", "Beta"] {
        assert!(!json.contains(secret), "{secret} leaked into {json}");
    }
}

#[test]
fn unseen_first_puts_never_answered_first() {
    let world = simple(&["old", "recent", "never"]);
    world.attempt("a1", T1, true, &[("old", "right", false)]);
    world.attempt("a2", T3, true, &[("recent", "right", false)]);

    let picked = world
        .pick(&QuestionFilter::default(), SessionOrder::UnseenFirst)
        .unwrap();

    assert_eq!(picked, world.ids(&["never", "old", "recent"]));
}

#[test]
fn due_first_needs_the_due_status() {
    let world = simple(&["q1"]);

    let refused = world.pick(&statuses(&[Wrong]), SessionOrder::DueFirst);

    assert_eq!(
        refused.unwrap_err().detail(),
        "A ordem Revisões primeiro exige o status Revisão vencida."
    );
}

#[test]
fn recent_errors_first_needs_an_error_status() {
    let world = simple(&["q1"]);

    let refused = world.pick(&statuses(&[Due]), SessionOrder::RecentErrorsFirst);

    assert_eq!(
        refused.unwrap_err().detail(),
        "A ordem Mais recentes primeiro exige o status Erradas ou Em branco."
    );
}

#[test]
fn recent_errors_first_puts_the_newest_error_first() {
    let world = simple(&["old", "new", "ok"]);
    world.attempt(
        "a1",
        T1,
        true,
        &[("old", "wrong", false), ("ok", "right", false)],
    );
    world.attempt("a2", T2, true, &[("new", "blank", false)]);

    let picked = world
        .pick(&statuses(&[Wrong, Blank]), SessionOrder::RecentErrorsFirst)
        .unwrap();

    assert_eq!(picked, world.ids(&["new", "old"]));
}

#[test]
fn due_or_wrong_questions_are_all_picked_with_due_first() {
    let world = simple(&["due_late", "due_early", "wrong_old", "wrong_new", "fine"]);
    world.attempt(
        "a1",
        T1,
        true,
        &[("wrong_old", "wrong", false), ("fine", "right", false)],
    );
    world.attempt("a2", T2, true, &[("wrong_new", "wrong", false)]);
    world.review_due("due_late", "2026-11-09T10:00:00.000Z");
    world.review_due("due_early", "2026-11-05T10:00:00.000Z");

    let picked = world
        .pick(&statuses(&[Due, Wrong]), SessionOrder::DueFirst)
        .unwrap();

    assert_eq!(
        picked,
        world.ids(&["due_early", "due_late", "wrong_new", "wrong_old"])
    );
}

#[test]
fn a_question_both_due_and_wrong_is_picked_once() {
    let world = simple(&["both", "wrong_only"]);
    world.attempt(
        "a1",
        T1,
        true,
        &[("both", "wrong", false), ("wrong_only", "wrong", false)],
    );
    world.review_due("both", "2026-11-05T10:00:00.000Z");

    let picked = world
        .pick(&statuses(&[Due, Wrong]), SessionOrder::DueFirst)
        .unwrap();

    assert_eq!(picked, world.ids(&["both", "wrong_only"]));
}

#[test]
fn held_questions_are_left_out() {
    let world = simple(&["q1", "q2"]);
    world.attempt("open", T1, false, &[("q1", "blank", false)]);

    let picked = world
        .pick(&QuestionFilter::default(), SessionOrder::Random)
        .unwrap();

    assert_eq!(picked, world.ids(&["q2"]));
}

fn many(count: usize) -> World {
    let names: Vec<String> = (0..count).map(|i| format!("q{i:02}")).collect();
    simple(&names.iter().map(String::as_str).collect::<Vec<_>>())
}

const ALL_ORDERS: [SessionOrder; 2] = [SessionOrder::UnseenFirst, SessionOrder::Random];

#[test]
fn page_two_starts_after_the_first_page() {
    let world = many(12);
    let filter = QuestionFilter::default();

    let first = world
        .pick_page(&filter, SessionOrder::Random, 1, PageSize::Five, 7)
        .unwrap();
    let second = world
        .pick_page(&filter, SessionOrder::Random, 2, PageSize::Five, 7)
        .unwrap();
    let all = world
        .pick_page(&filter, SessionOrder::Random, 1, PageSize::Twenty, 7)
        .unwrap();

    assert_eq!(first, all[..5]);
    assert_eq!(second, all[5..10]);
}

#[test]
fn the_last_page_holds_the_rest() {
    let world = many(12);

    let last = world
        .pick_page(
            &QuestionFilter::default(),
            SessionOrder::Random,
            3,
            PageSize::Five,
            7,
        )
        .unwrap();

    assert_eq!(last.len(), 2);
}

#[test]
fn pages_never_overlap_and_cover_everything_in_every_order() {
    let world = many(12);
    world.attempt(
        "a1",
        T1,
        true,
        &[("q00", "right", false), ("q01", "wrong", false)],
    );
    for order in ALL_ORDERS {
        let pages: Vec<Vec<QuestionId>> = (1..=3)
            .map(|page| {
                world
                    .pick_page(&QuestionFilter::default(), order, page, PageSize::Five, 3)
                    .unwrap()
            })
            .collect();

        let distinct: HashSet<&QuestionId> = pages.iter().flatten().collect();
        assert_eq!(distinct.len(), 12, "{order:?}");
    }
}

#[test]
fn the_same_seed_gives_the_same_pages_and_another_seed_a_different_order() {
    let world = many(12);
    let page = |seed| {
        world
            .pick_page(
                &QuestionFilter::default(),
                SessionOrder::Random,
                1,
                PageSize::Ten,
                seed,
            )
            .unwrap()
    };

    assert_eq!(page(1), page(1));
    assert_ne!(page(1), page(2));
}

#[test]
fn a_page_past_the_end_is_refused() {
    let world = many(12);

    for page in [0, 4] {
        let refused = world.pick_page(
            &QuestionFilter::default(),
            SessionOrder::Random,
            page,
            PageSize::Five,
            1,
        );

        assert!(
            refused
                .unwrap_err()
                .detail()
                .starts_with(&format!("A página {page} não existe")),
        );
    }
}

#[test]
fn the_first_page_of_nothing_is_empty() {
    let world = simple(&["q1"]);
    world.annul("q1");

    assert_eq!(
        world
            .pick(&QuestionFilter::default(), SessionOrder::Random)
            .unwrap(),
        []
    );
}

#[test]
fn the_summary_counts_pages_of_the_free_questions() {
    let world = many(12);
    world.attempt("open", T1, false, &[("q00", "blank", false)]);

    let pages = world.summary(&QuestionFilter::default()).pages_by_size;

    assert_eq!(
        pages,
        [
            PageCount {
                per_page: PageSize::Five,
                pages: 3
            },
            PageCount {
                per_page: PageSize::Ten,
                pages: 2
            },
            PageCount {
                per_page: PageSize::Twenty,
                pages: 1
            },
        ]
    );
}

#[test]
fn only_five_ten_and_twenty_are_page_sizes() {
    assert_eq!(PageSize::try_from(10), Ok(PageSize::Ten));
    assert!(PageSize::try_from(7).is_err());
    assert!(serde_json::from_str::<PageRequest>(r#"{"page":1,"perPage":7,"seed":1}"#).is_err());
}

#[test]
fn pages_never_overlap_with_the_orders_that_need_history() {
    let world = many(12);
    let wrong: Vec<(&str, &str, bool)> = ["q00", "q01", "q02", "q03", "q04", "q05", "q06"]
        .iter()
        .map(|name| (*name, "wrong", false))
        .collect();
    world.attempt("a1", T1, true, &wrong);
    world.review_due("q00", "2026-11-05T10:00:00.000Z");
    world.review_due("q09", "2026-11-06T10:00:00.000Z");
    let cases = [
        (statuses(&[Due, Wrong]), SessionOrder::DueFirst, 8),
        (
            statuses(&[Wrong, Blank]),
            SessionOrder::RecentErrorsFirst,
            7,
        ),
    ];

    for (filter, order, total) in cases {
        let pages: Vec<QuestionId> = (1..=2)
            .flat_map(|page| {
                world
                    .pick_page(&filter, order, page, PageSize::Five, 3)
                    .unwrap()
            })
            .collect();

        let distinct: HashSet<&QuestionId> = pages.iter().collect();
        assert_eq!((pages.len(), distinct.len()), (total, total), "{order:?}");
    }
}

#[test]
fn an_open_attempt_does_not_change_the_order_of_the_other_questions() {
    let world = many(12);
    let filter = QuestionFilter::default();
    let before = world
        .pick_page(&filter, SessionOrder::Random, 1, PageSize::Twenty, 5)
        .unwrap();
    world.attempt("open", T1, false, &[("q05", "blank", false)]);
    let held = world.id("q05");

    let after = world
        .pick_page(&filter, SessionOrder::Random, 1, PageSize::Twenty, 5)
        .unwrap();

    let expected: Vec<QuestionId> = before.into_iter().filter(|id| *id != held).collect();
    assert_eq!(after, expected);
}
