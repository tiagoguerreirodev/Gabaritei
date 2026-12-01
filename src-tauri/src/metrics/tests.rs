use super::csv::cell;
use super::*;
use crate::attempts::{FeedbackMode, SourceKind};
use crate::bank::catalog::CollectionKind;
use crate::bank::question::tests::multiple;
use crate::bank::{TopicPath, import_questions};
use crate::db::Database;
use crate::ids::{AnswerId, CollectionId};
use rusqlite::params;
use std::sync::atomic::{AtomicU32, Ordering};

const T0: &str = "2026-11-01T10:00:00.000Z";

/// Zero-padded so that answer ids sort in insertion order.
static NEXT_ANSWER: AtomicU32 = AtomicU32::new(0);

type Path = (&'static str, &'static str, &'static str);
type Spec<'a> = (&'a str, &'a [Path]);

/// Fixture builder: questions are `(local id, [topic paths])`; every question's key is `o0`.
struct Fixture {
    db: Database,
    ids: BTreeMap<String, QuestionId>,
}

fn fixture(questions: &[Spec]) -> Fixture {
    let db = Database::open_in_memory().unwrap();
    let inputs: Vec<_> = questions
        .iter()
        .map(|(local, topics)| {
            let mut input = multiple(local, &format!("Enunciado {local}"), 0);
            input.topics = topics
                .iter()
                .map(|(a, m, t)| TopicPath::new(a, m, t))
                .collect();
            input
        })
        .collect();
    let ids = db
        .transaction(|tx| Ok(import_questions(tx, inputs, T0)?.ids_by_local_id))
        .unwrap();
    Fixture {
        db,
        ids: ids.into_iter().collect(),
    }
}

impl Fixture {
    fn id(&self, local: &str) -> QuestionId {
        self.ids[local].clone()
    }

    /// Option ids are content hashes, so tests say `o0` for the key and `o1` for a wrong
    /// option and this finds the real ids.
    fn option(&self, local: &str, symbol: &str) -> String {
        self.db
            .with(|conn| {
                let (answer, options): (String, String) = conn.query_row(
                    "SELECT answer_id, options FROM questions WHERE id = ?1",
                    params![self.id(local)],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                if symbol == "o0" {
                    return Ok(answer);
                }
                let options: Vec<serde_json::Value> = serde_json::from_str(&options).unwrap();
                Ok(options
                    .iter()
                    .map(|o| o["id"].as_str().unwrap().to_owned())
                    .find(|id| *id != answer)
                    .unwrap())
            })
            .unwrap()
    }

    /// A collection holding the given questions, with optional tags.
    fn collection(&self, id: &str, contest: Option<&str>, board: Option<&str>, locals: &[&str]) {
        let id = CollectionId::from(id);
        self.db
            .transaction(|tx| {
                tx.execute(
                    "INSERT INTO collections (id, title, kind, contest, board, created_at)
                     VALUES (?1, ?1, ?2, ?3, ?4, ?5)",
                    params![id, CollectionKind::Imported, contest, board, T0],
                )?;
                for (i, local) in locals.iter().enumerate() {
                    tx.execute(
                        "INSERT INTO collection_items (collection_id, position, question_id)
                         VALUES (?1, ?2, ?3)",
                        params![id, i as i64, self.id(local)],
                    )?;
                }
                Ok(())
            })
            .unwrap();
    }

    /// One answer to `local`, given at `at`. `choice` is `o0` for the key, `o1` for a wrong option.
    fn answer(&self, local: &str, choice: &str, at: &str) {
        // Resolve the option id first: `option` takes the database lock itself.
        let question_id = self.id(local);
        let choice = self.option(local, choice);
        self.db
            .transaction(|tx| {
                tx.execute(
                    "INSERT INTO answers (id, question_id, choice, answered_at)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        AnswerId::from(format!(
                            "a{:08}",
                            NEXT_ANSWER.fetch_add(1, Ordering::Relaxed)
                        )),
                        question_id,
                        choice,
                        at
                    ],
                )?;
                Ok(())
            })
            .unwrap();
    }

    /// Every `(local id, choice)` answered at the same time.
    fn answers(&self, at: &str, answers: &[(&str, &str)]) {
        for (local, choice) in answers {
            self.answer(local, choice, at);
        }
    }

    fn answers_at(&self, answers: &[(&str, &str, &str)]) {
        for (local, choice, at) in answers {
            self.answer(local, choice, at);
        }
    }

    /// An unfinished attempt holding the given questions, for the home summary's open-attempt
    /// counts.
    fn open_attempt(&self, id: &str, locals: &[&str]) {
        let questions: Vec<_> = locals.iter().map(|local| self.id(local)).collect();
        self.db
            .transaction(|tx| {
                tx.execute(
                    "INSERT INTO attempts (id, source_kind, feedback_mode, started_at)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![id, SourceKind::Collection, FeedbackMode::Study, T0],
                )?;
                for (position, question_id) in questions.iter().enumerate() {
                    tx.execute(
                        "INSERT INTO responses (attempt_id, position, question_id, snapshot)
                         VALUES (?1, ?2, ?3, '{}')",
                        params![id, position as i64, question_id],
                    )?;
                }
                Ok(())
            })
            .unwrap();
    }

    fn query(&self, query: &PerformanceQuery) -> Performance {
        self.db.with(|conn| performance(conn, query)).unwrap()
    }

    fn all(&self) -> Performance {
        self.query(&PerformanceQuery::default())
    }

    fn set(&self, local: &str, sql: &str) {
        self.db
            .transaction(|tx| {
                tx.execute(sql, params![self.id(local)])?;
                Ok(())
            })
            .unwrap();
    }
}

const D: Path = ("Direito", "Constitucional", "Controle");
const D2: Path = ("Direito", "Constitucional", "Direitos fundamentais");
const P: Path = ("Português", "Gramática", "Crase");

#[test]
fn topic_strength_uses_the_latest_answer_per_question() {
    let f = fixture(&[("q1", &[D])]);
    f.answer("q1", "o0", T0);
    f.answer("q1", "o1", "2026-11-02T10:00:00.000Z");
    let topic = &f.all().areas[0].matters[0].topics[0];
    assert_eq!((topic.stats.score.correct, topic.stats.score.wrong), (0, 1));
}

#[test]
fn trend_counts_every_answer() {
    let f = fixture(&[("q1", &[D])]);
    f.answer("q1", "o0", T0);
    f.answer("q1", "o1", "2026-11-01T12:00:00.000Z");
    let weeks: Vec<_> = f
        .all()
        .trend
        .iter()
        .map(|w| (w.week_start.clone(), w.answered, w.accuracy))
        .collect();
    assert_eq!(weeks, [("2026-10-26".to_owned(), 2, Some(0.5))]);
}

#[test]
fn the_latest_answer_is_the_one_given_last_whatever_the_insertion_order() {
    let f = fixture(&[("q1", &[D])]);
    f.answer("q1", "o0", "2026-11-03T09:00:00.000Z");
    f.answer("q1", "o1", "2026-11-02T10:00:00.000Z");
    let score = f.all().overall.score;
    assert_eq!((score.correct, score.wrong), (1, 0));
}

#[test]
fn answers_given_at_the_same_instant_are_ranked_by_id() {
    let f = fixture(&[("q1", &[D])]);
    f.answer("q1", "o0", T0);
    f.answer("q1", "o1", T0);
    let score = f.all().overall.score;
    assert_eq!(
        (score.correct, score.wrong),
        (0, 1),
        "the larger id is the later answer"
    );
}

#[test]
fn a_question_never_answered_is_blank_and_not_covered() {
    let f = fixture(&[("q1", &[D])]);
    let p = f.all();
    assert_eq!(p.overall.score.evaluated, 0);
    assert_eq!(p.overall.available, 1);
    assert_eq!(p.overall.coverage, Some(0.0));
    assert!(p.trend.is_empty());
    assert!(p.weakest.is_empty());
}

#[test]
fn a_question_counts_once_per_group_even_with_several_topics() {
    let f = fixture(&[("q1", &[D, D2]), ("q2", &[D2]), ("q3", &[P])]);
    f.answers(
        "2026-11-02T10:00:00.000Z",
        &[("q1", "o0"), ("q2", "o1"), ("q3", "o0")],
    );
    let p = f.all();
    assert_eq!(p.overall.score.evaluated, 3);
    let direito = p.areas.iter().find(|a| a.name == "Direito").unwrap();
    assert_eq!(
        direito.stats.score.evaluated, 2,
        "q1 is in two topics of one matter"
    );
    let constitucional = &direito.matters[0];
    assert_eq!(constitucional.stats.score.evaluated, 2);
    let by_name = |name: &str| {
        constitucional
            .topics
            .iter()
            .find(|t| t.name == name)
            .unwrap()
    };
    assert_eq!(by_name("Controle").stats.score.evaluated, 1);
    assert_eq!(by_name("Direitos fundamentais").stats.score.evaluated, 2);
}

fn bank_with_tagged_collections() -> Fixture {
    let f = fixture(&[("q1", &[D]), ("q2", &[D]), ("q3", &[D])]);
    f.collection("c1", Some("TRT"), Some("Cebraspe"), &["q1"]);
    f.collection("c2", Some("INSS"), Some("FGV"), &["q2", "q1"]);
    f.collection("c3", None, None, &["q3"]);
    f.answers(
        "2026-11-02T10:00:00.000Z",
        &[("q1", "o0"), ("q2", "o1"), ("q3", "o0")],
    );
    f
}

#[test]
fn the_contest_filter_includes_a_question_in_each_matching_collection() {
    let f = bank_with_tagged_collections();
    let contest = |c: &str| {
        f.query(&PerformanceQuery {
            contest: Some(c.into()),
            ..Default::default()
        })
    };
    // q1 belongs to both collections, so it appears under both contests.
    assert_eq!(contest("TRT").overall.score.evaluated, 1);
    assert_eq!(contest("INSS").overall.score.evaluated, 2);
    assert_eq!(contest("INSS").overall.available, 2);
}

#[test]
fn the_board_filter_includes_matching_collections() {
    let f = bank_with_tagged_collections();
    let board = f.query(&PerformanceQuery {
        board: Some("FGV".into()),
        ..Default::default()
    });
    assert_eq!(board.overall.score.evaluated, 2);
}

#[test]
fn the_two_filters_must_match_the_same_collection() {
    let f = bank_with_tagged_collections();
    let both = f.query(&PerformanceQuery {
        contest: Some("TRT".into()),
        board: Some("FGV".into()),
        ..Default::default()
    });
    assert_eq!(
        both.overall.score.evaluated, 0,
        "q1 is in a TRT collection and in an FGV one, but never in a TRT collection by FGV"
    );
    f.collection("c4", Some("TRT"), Some("FGV"), &["q3"]);
    let both = f.query(&PerformanceQuery {
        contest: Some("TRT".into()),
        board: Some("FGV".into()),
        ..Default::default()
    });
    assert_eq!(
        both.overall.score.evaluated, 1,
        "q3 is in a TRT collection by FGV"
    );
}

#[test]
fn empty_tags_disable_filtering() {
    let f = bank_with_tagged_collections();
    // Empty strings mean "no filter".
    let none = f.query(&PerformanceQuery {
        contest: Some(String::new()),
        ..Default::default()
    });
    assert_eq!(none.overall.score.evaluated, 3);
}

#[test]
fn filter_options_list_the_collections_tags() {
    let f = bank_with_tagged_collections();
    assert_eq!(f.all().filters.contests, ["INSS", "TRT"]);
    assert_eq!(f.all().filters.boards, ["Cebraspe", "FGV"]);
}

#[test]
fn an_answer_key_correction_rescores_results() {
    let f = fixture(&[("q1", &[D])]);
    f.answers("2026-11-02T10:00:00.000Z", &[("q1", "o1")]);
    assert_eq!(f.all().overall.score.wrong, 1);
    let other = f.option("q1", "o1");
    f.set(
        "q1",
        &format!("UPDATE questions SET answer_id = '{other}' WHERE id = ?1"),
    );
    let p = f.all();
    assert_eq!(p.overall.score.correct, 1);
    assert_eq!(p.overall.score.wrong, 0);
    assert_eq!(p.trend[0].correct, 1);
}

#[test]
fn annulled_questions_leave_the_denominators() {
    let f = fixture(&[("q1", &[D]), ("q2", &[D])]);
    f.answers("2026-11-02T10:00:00.000Z", &[("q1", "o0"), ("q2", "o1")]);
    let before = f.all();
    assert_eq!(before.overall.score.achievement, Some(0.5));
    assert_eq!(before.overall.available, 2);
    f.set("q2", "UPDATE questions SET annulled = 1 WHERE id = ?1");
    let after = f.all();
    assert_eq!(after.overall.score.evaluated, 1);
    assert_eq!(after.overall.score.annulled, 1);
    assert_eq!(after.overall.score.achievement, Some(1.0));
    assert_eq!(after.overall.available, 1);
    assert_eq!(after.overall.coverage, Some(1.0));
    assert_eq!(
        after.trend[0].answered, 1,
        "annulled answers leave the trend"
    );
}

#[test]
fn unanswered_questions_are_available_but_not_evaluated() {
    let f = fixture(&[("q1", &[D]), ("q2", &[D]), ("q3", &[D]), ("q4", &[D])]);
    f.answers("2026-11-02T10:00:00.000Z", &[("q1", "o0"), ("q2", "o1")]);
    let s = f.all().overall;
    assert_eq!((s.score.correct, s.score.wrong, s.score.blank), (1, 1, 0));
    assert_eq!(s.score.evaluated, 2);
    assert_eq!(s.score.achievement, Some(0.5));
    assert_eq!(s.score.accuracy, Some(0.5));
    assert_eq!((s.answered, s.available), (2, 4));
    assert_eq!(s.coverage, Some(0.5));
}

fn performance_with_strong_weak_and_unseen_groups() -> Performance {
    let strong: Vec<String> = (0..5).map(|i| format!("s{i}")).collect();
    let mut questions: Vec<Spec> = strong.iter().map(|k| (k.as_str(), &[D][..])).collect();
    questions.push(("w1", &[P]));
    questions.push(("w2", &[P]));
    questions.push(("unseen", &[("Informática", "Redes", "TCP")]));
    let f = fixture(&questions);
    let mut responses: Vec<(&str, &str)> = strong.iter().map(|k| (k.as_str(), "o0")).collect();
    responses.push(("w1", "o1"));
    responses.push(("w2", "o0"));
    f.answers("2026-11-02T10:00:00.000Z", &responses);
    f.all()
}

#[test]
fn small_samples_are_flagged() {
    let p = performance_with_strong_weak_and_unseen_groups();
    assert!(p.areas[0].stats.small_sample, "2 answers is under 5");
    assert!(!p.areas[1].stats.small_sample, "5 answers is enough");
}

#[test]
fn areas_are_sorted_from_weakest_to_unseen() {
    let p = performance_with_strong_weak_and_unseen_groups();
    let names: Vec<&str> = p.areas.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(
        names,
        ["Português", "Direito", "Informática"],
        "weakest first, unseen last"
    );
}

#[test]
fn the_weakest_topics_list_excludes_unseen_topics() {
    let p = performance_with_strong_weak_and_unseen_groups();
    assert_eq!(p.weakest.len(), 2, "topics never answered are not weak");
    assert_eq!(p.weakest[0].topic, "Crase");
    assert_eq!(p.weakest[1].topic, "Controle");
}

#[test]
fn weak_topics_carry_their_own_weekly_trend() {
    let p = performance_with_strong_weak_and_unseen_groups();
    let weak = &p.weakest[0];
    let weeks: Vec<(&str, u32, u32)> = weak
        .trend
        .iter()
        .map(|w| (w.week_start.as_str(), w.answered, w.correct))
        .collect();
    assert_eq!(weak.topic, "Crase");
    assert_eq!(weeks, [("2026-11-02", 2, 1)]);
}

#[test]
fn weekly_trend_uses_iso_weeks_in_local_time() {
    let f = fixture(&[("q1", &[D])]);
    // Sunday 22 Nov 23:30 in Brasília is Monday 23 Nov 02:30 UTC; Monday 16 Nov is a week start.
    let answers = [
        ("q1", "o0", "2026-11-16T03:00:00.000Z"), // Mon 00:00 local → week of 16
        ("q1", "o1", "2026-11-16T02:59:59.000Z"), // Sun 23:59 local → week of 9
        ("q1", "o0", "2026-11-23T02:30:00.000Z"), // Sun 23:30 local → week of 16
        ("q1", "o0", "2026-11-23T03:00:00.000Z"), // Mon 00:00 local → week of 23
    ];
    f.answers_at(&answers);
    let local = f.query(&PerformanceQuery {
        utc_offset_minutes: -180,
        ..Default::default()
    });
    let weeks: Vec<(&str, u32, u32)> = local
        .trend
        .iter()
        .map(|w| (w.week_start.as_str(), w.answered, w.correct))
        .collect();
    assert_eq!(
        weeks,
        [
            ("2026-11-09", 1, 0),
            ("2026-11-16", 2, 2),
            ("2026-11-23", 1, 1)
        ]
    );
    assert_eq!(local.trend[1].accuracy, Some(1.0));
    let utc = f.query(&PerformanceQuery::default());
    let weeks: Vec<(&str, u32)> = utc
        .trend
        .iter()
        .map(|w| (w.week_start.as_str(), w.answered))
        .collect();
    assert_eq!(
        weeks,
        [("2026-11-16", 2), ("2026-11-23", 2)],
        "without the offset, the same answers fall into different weeks"
    );
}

#[test]
fn each_topic_has_its_own_weekly_trend() {
    let f = fixture(&[("q1", &[D]), ("q2", &[P])]);
    f.answers_at(&[
        ("q1", "o0", "2026-11-10T12:00:00.000Z"),
        ("q2", "o1", "2026-11-17T12:00:00.000Z"),
    ]);
    let p = f.all();
    let trend_of = |topic: &str| -> Vec<(String, u32, u32)> {
        p.areas
            .iter()
            .flat_map(|a| &a.matters)
            .flat_map(|m| &m.topics)
            .find(|t| t.name == topic)
            .unwrap()
            .trend
            .iter()
            .map(|w| (w.week_start.clone(), w.answered, w.correct))
            .collect()
    };
    assert_eq!(trend_of("Controle"), [("2026-11-09".to_owned(), 1, 1)]);
    assert_eq!(trend_of("Crase"), [("2026-11-16".to_owned(), 1, 0)]);
}

#[test]
fn topic_trend_keeps_only_the_latest_weeks() {
    let f = fixture(&[("q1", &[D])]);
    let answers: Vec<String> = (0..10)
        .map(|week| {
            format!(
                "2026-0{}-{:02}T12:00:00.000Z",
                1 + week / 4,
                5 + (week % 4) * 7
            )
        })
        .collect();
    let responses: Vec<_> = answers.iter().map(|at| ("q1", "o0", at.as_str())).collect();
    f.answers_at(&responses);
    let p = f.all();
    let topic = &p.areas[0].matters[0].topics[0];
    assert_eq!(p.trend.len(), 10, "the overall trend keeps every week");
    assert_eq!(topic.trend.len(), TOPIC_TREND_WEEKS);
    assert_eq!(
        topic.trend.last().unwrap().week_start,
        p.trend[9].week_start
    );
}

#[test]
fn weeks_cross_the_year_boundary() {
    let f = fixture(&[("q1", &[D])]);
    // Thursday 1 Jan 2026 belongs to the ISO week starting Monday 29 Dec 2025.
    f.answers_at(&[("q1", "o0", "2026-01-01T12:00:00.000Z")]);
    assert_eq!(f.all().trend[0].week_start, "2025-12-29");
}

fn export_with_special_characters() -> String {
    let f = fixture(&[("q1", &[("=HYPERLINK(\"x\")", "Mat;éria", "-Assunto")])]);
    f.answers("2026-11-02T10:00:00.000Z", &[("q1", "o0")]);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desempenho.csv");
    export_csv(&path, &f.all()).unwrap();
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn csv_uses_semicolons_with_a_bom() {
    let csv = export_with_special_characters();
    assert!(csv.starts_with('\u{feff}'));
    let lines: Vec<&str> = csv.trim_end().split("\r\n").collect();
    assert_eq!(lines.len(), 5, "header, overall, area, matter, topic");
    assert!(lines[0].starts_with("\u{feff}Nível;Área;Matéria;Assunto;"));
    assert_eq!(lines[1], "Geral;;;;1;0;0;0;1;100,0;100,0;1;100,0");
}

#[test]
fn csv_escapes_topic_path_cells() {
    let csv = export_with_special_characters();
    let lines: Vec<&str> = csv.trim_end().split("\r\n").collect();
    assert!(
        lines[2].starts_with("Área;\"'=HYPERLINK(\"\"x\"\")\";"),
        "guarded with an apostrophe, then quoted because it contains quotes: {}",
        lines[2]
    );
    assert!(lines[3].contains("\"Mat;éria\""));
    assert!(lines[4].contains(";'-Assunto;"));
}

#[test]
fn cells_guard_formula_prefixes() {
    assert_eq!(cell("normal"), "normal");
    assert_eq!(cell("=1+1"), "'=1+1");
    assert_eq!(cell("+55"), "'+55");
    assert_eq!(cell("@x"), "'@x");
    assert_eq!(cell("\tx"), "'\tx");
}

#[test]
fn cells_quote_csv_delimiters() {
    assert_eq!(cell("a;b"), "\"a;b\"");
    assert_eq!(cell("a\"b"), "\"a\"\"b\"");
}

#[test]
fn cells_guard_formulas_before_quoting() {
    assert_eq!(cell("=a;b"), "\"'=a;b\"");
}

#[test]
fn an_empty_bank_has_no_metrics() {
    let p = fixture(&[]).all();
    assert_eq!(p.overall.score.evaluated, 0);
    assert_eq!(p.overall.coverage, None);
    assert!(p.areas.is_empty() && p.weakest.is_empty() && p.trend.is_empty());
}

/// `cargo test --manifest-path src-tauri/Cargo.toml metrics_timing -- --ignored --nocapture`
#[test]
#[ignore = "timing run for 10k questions and 50k answers"]
fn metrics_timing() {
    let db = Database::open_in_memory().unwrap();
    let inputs: Vec<_> = (0..10_000)
        .map(|i| {
            let mut q = multiple(&format!("q{i}"), &format!("Enunciado {i}"), 0);
            q.topics = vec![TopicPath::new(
                &format!("Área {}", i % 8),
                &format!("Matéria {}", i % 40),
                &format!("Assunto {}", i % 400),
            )];
            q
        })
        .collect();
    let ids = db
        .transaction(|tx| {
            let map = import_questions(tx, inputs, T0)?.ids_by_local_id;
            for n in 0..50_000 {
                let (day, q) = (n / 1000, &map[&format!("q{}", n % 10_000)]);
                tx.execute(
                    "INSERT INTO answers (id, question_id, choice, answered_at)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        format!("a{n}"),
                        q,
                        if n % 3 == 0 { "o1" } else { "o0" },
                        format!("2026-{:02}-{:02}T10:00:00.000Z", 1 + day / 28, 1 + day % 28)
                    ],
                )?;
            }
            Ok(map.len())
        })
        .unwrap();
    let started = std::time::Instant::now();
    let p = db
        .with(|c| performance(c, &PerformanceQuery::default()))
        .unwrap();
    println!(
        "performance() over {ids} questions and 50000 answers: {:?} ({} areas, {} weeks)",
        started.elapsed(),
        p.areas.len(),
        p.trend.len()
    );
}

#[test]
fn bank_tree_carries_coverage_and_accuracy_at_every_level() {
    let f = fixture(&[("q1", &[D]), ("q2", &[D]), ("q3", &[P])]);
    f.answers("2026-11-02T10:00:00.000Z", &[("q1", "o0"), ("q2", "o1")]);
    let tree = f.db.with(|c| crate::bank::catalog::topic_tree(c)).unwrap();
    let topic = |name: &str| {
        let topic = tree
            .areas
            .iter()
            .flat_map(|a| &a.matters)
            .flat_map(|m| &m.topics)
            .find(|t| t.name == name)
            .unwrap();
        (topic.stats.score.accuracy, topic.stats.coverage)
    };
    assert_eq!(topic("Controle"), (Some(0.5), Some(1.0)));
    assert_eq!(topic("Crase"), (None, Some(0.0)), "never answered");
    let matters: Vec<_> = tree
        .areas
        .iter()
        .flat_map(|a| &a.matters)
        .map(|m| (m.name.as_str(), m.stats.questions, m.stats.answered))
        .collect();
    assert_eq!(matters, [("Constitucional", 2, 2), ("Gramática", 1, 0)]);
}

#[test]
fn tags_are_compared_without_surrounding_whitespace() {
    let f = fixture(&[("q1", &[D])]);
    f.collection("c1", Some("TRT "), Some(" FGV"), &["q1"]);
    f.answers("2026-11-02T10:00:00.000Z", &[("q1", "o0")]);
    assert_eq!(f.all().filters.contests, ["TRT"]);
    assert_eq!(f.all().filters.boards, ["FGV"]);
    let p = f.query(&PerformanceQuery {
        contest: Some("TRT".into()),
        board: Some("FGV".into()),
        ..Default::default()
    });
    assert_eq!(p.overall.score.evaluated, 1);
}

#[test]
fn absurd_time_zone_offsets_are_clamped() {
    let f = fixture(&[("q1", &[D])]);
    f.answers("2026-11-02T10:00:00.000Z", &[("q1", "o0")]);
    let week = |offset: i32| {
        f.query(&PerformanceQuery {
            utc_offset_minutes: offset,
            ..Default::default()
        })
        .trend[0]
            .week_start
            .clone()
    };
    // 10:00 UTC on Monday 2 Nov: UTC+14 is Tuesday 3 Nov (same week), UTC-12 is Sunday 1 Nov.
    assert_eq!(week(i32::MAX), "2026-11-02", "clamped to UTC+14");
    assert_eq!(week(14 * 60), "2026-11-02");
    assert_eq!(week(i32::MIN), "2026-10-26", "clamped to UTC-12");
    assert_eq!(week(-12 * 60), "2026-10-26");
}

#[test]
fn home_counts_as_held_only_the_due_reviews_that_sit_in_an_open_attempt() {
    let f = fixture(&[("q1", &[D]), ("q2", &[D]), ("q3", &[D]), ("q4", &[D])]);
    // q1: open attempt. q2: only answered. q3: nothing. q4: open attempt, not due.
    f.open_attempt("open", &["q1", "q4"]);
    f.answer("q2", "o0", "2026-11-02T10:00:00.000Z");
    f.db.transaction(|tx| {
        for (local, due) in [
            ("q1", "2026-11-10T00:00:00.000Z"),
            ("q2", "2026-11-10T00:00:00.000Z"),
            ("q3", "2026-11-10T00:00:00.000Z"),
            ("q4", "2026-12-10T00:00:00.000Z"),
        ] {
            tx.execute(
                "INSERT INTO review_state (question_id, due_at, state) VALUES (?1, ?2, '{}')",
                params![f.id(local), due],
            )?;
        }
        Ok(())
    })
    .unwrap();

    let home = f.db.with(|c| home(c, "2026-11-20T00:00:00.000Z")).unwrap();

    assert_eq!(home.due_reviews, 3, "q1, q2 and q3 are due; q4 is not");
    assert_eq!(
        home.due_in_open_attempt, 1,
        "only q1 is due and held by an open attempt"
    );
}

fn home_with_bank_activity() -> HomeSummary {
    let f = fixture(&[("q1", &[D]), ("q2", &[P])]);
    f.collection("c1", None, None, &["q1", "q2"]);
    f.answers("2026-11-02T10:00:00.000Z", &[("q1", "o0")]);
    f.db.transaction(|tx| {
        tx.execute(
            "INSERT INTO attempts (id, source_kind, source_ref, feedback_mode, started_at)
             VALUES ('open', ?1, 'c1', ?2, '2026-11-05T09:00:00.000Z')",
            params![SourceKind::Collection, FeedbackMode::Exam],
        )?;
        for (i, local) in ["q1", "q2"].iter().enumerate() {
            tx.execute(
                "INSERT INTO responses (attempt_id, position, question_id, snapshot, choice)
                 VALUES ('open', ?1, ?2, '{}', ?3)",
                params![i as i64, f.id(local), (i == 0).then_some("x")],
            )?;
        }
        tx.execute(
            "INSERT INTO review_state (question_id, due_at, state) VALUES
               (?1, '2026-11-10T00:00:00.000Z', '{}'), (?2, '2026-12-10T00:00:00.000Z', '{}')",
            params![f.id("q1"), f.id("q2")],
        )?;
        tx.execute(
            "INSERT INTO drafts (id, created_at, status, request, package) VALUES
               ('d1', ?1, ?2, '{}', '{}'), ('d2', ?1, ?3, '{}', '{}')",
            params![T0, DraftStatus::Review, DraftStatus::Discarded],
        )?;
        Ok(())
    })
    .unwrap();
    f.db.with(|c| home(c, "2026-11-20T00:00:00.000Z")).unwrap()
}

#[test]
fn home_summarizes_the_bank() {
    let home = home_with_bank_activity();
    assert_eq!(
        (home.questions, home.overall.score.correct, home.areas.len()),
        (2, 1, 2)
    );
}

#[test]
fn home_suggests_the_weakest_evaluated_topic() {
    let weakest = home_with_bank_activity().weakest_topic.map(|t| t.topic);
    assert_eq!(
        weakest.as_deref(),
        Some("Controle"),
        "Crase has nothing evaluated"
    );
}

#[test]
fn home_has_no_weakest_topic_before_any_answer() {
    let f = fixture(&[("q1", &[D])]);
    let home = f.db.with(|c| home(c, T0)).unwrap();
    assert_eq!(home.weakest_topic, None);
}

#[test]
fn home_summarizes_due_reviews() {
    let home = home_with_bank_activity();
    assert_eq!((home.due_reviews, home.due_in_open_attempt), (1, 1));
}

#[test]
fn home_counts_drafts_waiting_for_review() {
    assert_eq!(home_with_bank_activity().drafts_waiting, 1);
}

#[test]
fn home_reports_active_attempts() {
    let home = home_with_bank_activity();
    assert_eq!(home.active_attempts.len(), 1);
    let open = &home.active_attempts[0];
    assert_eq!(
        (open.id.as_str(), open.answered, open.total),
        ("open", 1, 2)
    );
    assert_eq!(open.title, "c1", "falls back to the collection's title");
}
