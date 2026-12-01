//! Read-only views for browsing the bank: the topic tree and collections (spec §3.1, Banco).
//!
//! These views never include answer keys or explanations (AGENTS.md rule 1).

use std::collections::HashMap;

use super::tags::FilterOptions;
use crate::ordering::cmp_pt;
pub use crate::ordering::fold;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::attempts::{Score, outcome};
use crate::error::{AppError, AppResult};
use crate::ids::CollectionId;
use crate::metrics::{self, AreaStats};

/// Default and maximum page sizes for the collections list.
pub const DEFAULT_PAGE_SIZE: u32 = 20;
pub const MAX_PAGE_SIZE: u32 = 100;

// ---- Topic tree ------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TopicTree {
    pub areas: Vec<AreaStats>,
    /// Questions in the bank (each counted once).
    pub questions: u32,
}

/// Area › matter › topic with distinct question counts and strength at every level, in
/// Portuguese name order, including topics created ahead of time that have no questions yet. A question filed under two topics of the same matter counts once
/// for that matter.
pub fn topic_tree(conn: &Connection) -> AppResult<TopicTree> {
    let mut areas = metrics::bank_strength(conn)?;
    for area in &mut areas {
        for matter in &mut area.matters {
            matter.topics.sort_by(|a, b| cmp_pt(&a.name, &b.name));
        }
        area.matters.sort_by(|a, b| cmp_pt(&a.name, &b.name));
    }
    areas.sort_by(|a, b| cmp_pt(&a.name, &b.name));
    let questions = conn.query_row("SELECT COUNT(*) FROM questions", [], |r| r.get(0))?;
    Ok(TopicTree { areas, questions })
}

/// Suggestions and the canonical spelling for each level of a generation topic.
#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TopicChoices {
    pub path: super::TopicPath,
    pub matters: Vec<String>,
    pub topics: Vec<String>,
    pub questions: Option<u32>,
    pub is_new: bool,
}

fn matching_name<'a>(choices: &'a [String], typed: &str) -> Option<&'a str> {
    let typed = typed.trim();
    choices
        .iter()
        .find(|s| s.as_str() == typed)
        .or_else(|| {
            let key = fold(typed);
            choices.iter().find(|s| fold(s) == key)
        })
        .map(String::as_str)
}

/// Reads names from the taxonomy index. Only the selected topic needs a question count.
pub fn topic_choices(conn: &Connection, typed: &super::TopicPath) -> AppResult<TopicChoices> {
    fn names(conn: &Connection, sql: &str, args: &[&str]) -> AppResult<Vec<String>> {
        let mut values = conn
            .prepare(sql)?
            .query_map(rusqlite::params_from_iter(args), |row| row.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
        values.sort_by(|a, b| cmp_pt(a, b));
        Ok(values)
    }
    let areas = names(conn, "SELECT DISTINCT area FROM topics", &[])?;
    let area = matching_name(&areas, &typed.area).unwrap_or(typed.area.trim());
    let matters = names(
        conn,
        "SELECT DISTINCT matter FROM topics WHERE area = ?1",
        &[area],
    )?;
    let matter = matching_name(&matters, &typed.matter).unwrap_or(typed.matter.trim());
    let topics = names(
        conn,
        "SELECT topic FROM topics WHERE area = ?1 AND matter = ?2",
        &[area, matter],
    )?;
    let found = matching_name(&topics, &typed.topic);
    let path = super::TopicPath::new(area, matter, found.unwrap_or(typed.topic.trim()));
    let questions = found
        .map(|topic| {
            conn.query_row(
                "SELECT COUNT(*) FROM question_topics qt JOIN topics t ON t.id = qt.topic_id
         WHERE t.area = ?1 AND t.matter = ?2 AND t.topic = ?3",
                params![area, matter, topic],
                |row| row.get(0),
            )
        })
        .transpose()?;
    let is_new = questions.is_none()
        && [&path.area, &path.matter, &path.topic]
            .iter()
            .all(|s| !s.is_empty());
    Ok(TopicChoices {
        path,
        matters,
        topics,
        questions,
        is_new,
    })
}

// ---- Collections -----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum CollectionKind {
    Imported,
    Generated,
    Practice,
}

crate::enum_text::stored_enum!(CollectionKind {
        Imported => "imported",
        Generated => "generated",
        Practice => "practice",
});

/// Filters and page for the collections list. Empty strings mean "no filter".
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CollectionQuery {
    /// Matches the title, ignoring case and accents.
    pub search: String,
    pub contest: String,
    pub board: String,
    /// Zero-based.
    pub page: u32,
    /// 1–100; 0 means the default (20).
    pub page_size: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CollectionSummary {
    pub id: CollectionId,
    pub title: String,
    pub kind: CollectionKind,
    pub contest: Option<String>,
    pub board: Option<String>,
    pub questions: u32,
    pub created_at: String,
    /// Questions of the collection with at least one answer.
    pub answered: u32,
    /// *Aproveitamento* over the latest answer of each question under the current keys.
    /// Never-answered questions count as blank and annulled ones leave the score; `None` when
    /// nothing counts.
    pub achievement: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CollectionPage {
    pub items: Vec<CollectionSummary>,
    /// Collections matching the filters, across all pages.
    pub total: u32,
    pub page: u32,
    pub page_size: u32,
    /// Every contest and board used by some collection, for the filter menus.
    pub contests: Vec<String>,
    pub boards: Vec<String>,
}

fn all_collections(conn: &Connection) -> AppResult<Vec<CollectionSummary>> {
    let mut progress = answer_progress(conn)?;
    let mut stmt = conn.prepare(
        "SELECT c.id, c.title, c.kind, c.contest, c.board, c.created_at,
                (SELECT COUNT(*) FROM collection_items ci WHERE ci.collection_id = c.id)
         FROM collections c",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, CollectionId>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, CollectionKind>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, u32>(6)?,
        ))
    })?;
    rows.map(|row| {
        let (id, title, kind, contest, board, created_at, questions) = row?;
        let CollectionProgress { answered, score } = progress.remove(&id).unwrap_or_default();
        Ok(CollectionSummary {
            id,
            title,
            kind,
            contest,
            board,
            questions,
            created_at,
            answered,
            achievement: score.achievement,
        })
    })
    .collect()
}

#[derive(Default)]
struct CollectionProgress {
    answered: u32,
    score: Score,
}

/// Answered count and score of each collection from the latest answer of each of its questions,
/// derived from current question state so key corrections and annulments apply. One query for
/// every collection.
fn answer_progress(conn: &Connection) -> AppResult<HashMap<CollectionId, CollectionProgress>> {
    let mut stmt = conn.prepare(
        "SELECT ci.collection_id, q.answer_id, q.annulled,
                (SELECT a.choice FROM answers a WHERE a.question_id = q.id
                  ORDER BY a.answered_at DESC, a.id DESC LIMIT 1)
         FROM collection_items ci JOIN questions q ON q.id = ci.question_id",
    )?;
    let mut rows = stmt.query([])?;
    let mut progress = HashMap::<CollectionId, CollectionProgress>::new();
    while let Some(row) = rows.next()? {
        let answer_id: String = row.get(1)?;
        let annulled: bool = row.get(2)?;
        let choice: Option<String> = row.get(3)?;
        let entry = progress.entry(row.get(0)?).or_default();
        entry.answered += u32::from(choice.is_some());
        entry
            .score
            .record(outcome(choice.as_deref(), &answer_id, annulled.into()));
    }
    Ok(progress)
}

/// One page of collections matching the query, ordered by contest and then title.
pub fn collections(conn: &Connection, query: &CollectionQuery) -> AppResult<CollectionPage> {
    let page_size = match query.page_size {
        0 => DEFAULT_PAGE_SIZE,
        n => n.min(MAX_PAGE_SIZE),
    };
    let all = all_collections(conn)?;
    let FilterOptions { contests, boards } =
        FilterOptions::from_tags(all.iter().map(|c| (c.contest.clone(), c.board.clone())));

    let search = fold(query.search.trim());
    let mut matching: Vec<CollectionSummary> = all
        .into_iter()
        .filter(|c| search.is_empty() || fold(&c.title).contains(&search))
        .filter(|c| query.contest.is_empty() || c.contest.as_deref() == Some(&query.contest))
        .filter(|c| query.board.is_empty() || c.board.as_deref() == Some(&query.board))
        .collect();
    matching.sort_by(|a, b| {
        cmp_pt(
            a.contest.as_deref().unwrap_or(""),
            b.contest.as_deref().unwrap_or(""),
        )
        .then_with(|| cmp_pt(&a.title, &b.title))
        .then_with(|| a.id.cmp(&b.id))
    });

    let total = matching.len() as u32;
    let items = matching
        .into_iter()
        .skip((query.page * page_size) as usize)
        .take(page_size as usize)
        .collect();
    Ok(CollectionPage {
        items,
        total,
        page: query.page,
        page_size,
        contests,
        boards,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CollectionDetail {
    pub id: CollectionId,
    pub title: String,
    pub kind: CollectionKind,
    pub contest: Option<String>,
    pub board: Option<String>,
    pub questions: u32,
    pub created_at: String,
}

/// One collection.
pub fn collection(conn: &Connection, id: &CollectionId) -> AppResult<CollectionDetail> {
    let row = conn
        .query_row(
            "SELECT c.title, c.kind, c.contest, c.board, c.created_at,
                    (SELECT COUNT(*) FROM collection_items ci WHERE ci.collection_id = c.id)
             FROM collections c WHERE c.id = ?1",
            params![id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, CollectionKind>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, u32>(5)?,
                ))
            },
        )
        .optional()?;
    let Some((title, kind, contest, board, created_at, questions)) = row else {
        return Err(AppError::Invalid("Caderno não encontrado.".into()));
    };
    Ok(CollectionDetail {
        id: id.to_owned(),
        title,
        kind,
        contest,
        board,
        questions,
        created_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::question::tests::multiple;
    use crate::bank::{TopicPath, import_questions};
    use crate::db::Database;
    use crate::ids::QuestionId;

    const NOW: &str = "2026-11-19T12:00:00.000Z";

    /// Three questions: q1 in two topics of the same matter, q2 and q3 elsewhere.
    fn bank() -> (Database, Vec<QuestionId>) {
        let db = Database::open_in_memory().unwrap();
        let mut q1 = multiple("q1", "Um", 0);
        q1.topics = vec![
            TopicPath::new("Direito", "Constitucional", "Controle"),
            TopicPath::new("Direito", "Constitucional", "Ação direta"),
        ];
        let mut q2 = multiple("q2", "Dois", 0);
        q2.topics = vec![TopicPath::new("Direito", "Administrativo", "Servidores")];
        let mut q3 = multiple("q3", "Três", 0);
        q3.topics = vec![TopicPath::new("Informática", "Banco de dados", "SQL")];
        let ids = db
            .transaction(|tx| {
                let outcome = import_questions(tx, vec![q1, q2, q3], NOW)?;
                Ok(["q1", "q2", "q3"]
                    .map(|l| outcome.ids_by_local_id[l].clone())
                    .to_vec())
            })
            .unwrap();
        (db, ids)
    }

    #[test]
    fn the_tree_lists_topics_created_ahead_with_zero_questions() {
        let (db, _) = bank();
        db.with(|conn| {
            crate::bank::create_topic(conn, &TopicPath::new("História", "Brasil", "Império"))?;
            let tree = topic_tree(conn)?;
            let area = tree.areas.iter().find(|a| a.name == "História").unwrap();
            assert_eq!(area.stats.questions, 0);
            assert_eq!(area.matters[0].topics[0].name, "Império");
            assert_eq!(area.matters[0].topics[0].stats.questions, 0);
            Ok(())
        })
        .unwrap();
    }

    fn add_collection(
        db: &Database,
        id: &str,
        title: &str,
        contest: Option<&str>,
        board: Option<&str>,
        questions: &[QuestionId],
    ) {
        let id = CollectionId::from(id);
        db.transaction(|tx| {
            tx.execute(
                "INSERT INTO collections (id, title, kind, contest, board, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, title, CollectionKind::Imported, contest, board, NOW],
            )?;
            for (i, q) in questions.iter().enumerate() {
                tx.execute(
                    "INSERT INTO collection_items (collection_id, position, question_id)
                     VALUES (?1, ?2, ?3)",
                    params![id, i as i64, q],
                )?;
            }
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn topic_choices_recognize_accents_and_preserve_the_spelling_used_by_the_bank() {
        let (db, _) = bank();
        let choices = db
            .with(|conn| {
                topic_choices(
                    conn,
                    &TopicPath::new(" direito ", "CONSTITUCIONAL", "acao direta"),
                )
            })
            .unwrap();
        assert_eq!(
            (choices.path, choices.questions, choices.is_new),
            (
                TopicPath::new("Direito", "Constitucional", "Ação direta"),
                Some(1),
                false
            )
        );
    }

    #[test]
    fn topic_choices_only_mark_complete_unmatched_paths_as_new() {
        let (db, _) = bank();
        for (text, expected) in [("Novo", true), (" ", false)] {
            let choices = db
                .with(|conn| {
                    topic_choices(conn, &TopicPath::new("DIREITO", "constitucional", text))
                })
                .unwrap();
            assert_eq!((choices.questions, choices.is_new), (None, expected));
            assert!(choices.topics.contains(&"Ação direta".into()));
        }
    }

    #[test]
    fn fold_normalizes_text_for_search() {
        assert_eq!(
            fold("Administração Pública ÇÃO"),
            "administracao publica cao"
        );
    }

    #[test]
    fn tree_counts_distinct_questions_at_every_level() {
        let (db, _) = bank();
        let tree = db.with(|c| topic_tree(c)).unwrap();
        assert_eq!(tree.questions, 3);
        let names: Vec<&str> = tree.areas.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Direito", "Informática"]);

        let direito = &tree.areas[0];
        assert_eq!(direito.stats.questions, 2);
        let constitucional = &direito.matters[1];
        assert_eq!(constitucional.name, "Constitucional");
        assert_eq!(
            constitucional.stats.questions, 1,
            "q1 is in two topics but counts once"
        );
        let topics: Vec<(&str, u32)> = constitucional
            .topics
            .iter()
            .map(|t| (t.name.as_str(), t.stats.questions))
            .collect();
        assert_eq!(
            topics,
            [("Ação direta", 1), ("Controle", 1)],
            "accent-aware order"
        );
    }

    #[test]
    fn empty_bank_has_an_empty_tree() {
        let db = Database::open_in_memory().unwrap();
        let tree = db.with(|c| topic_tree(c)).unwrap();
        assert_eq!(
            tree,
            TopicTree {
                areas: vec![],
                questions: 0
            }
        );
    }

    fn sample_collections() -> Database {
        let (db, ids) = bank();
        add_collection(
            &db,
            "c1",
            "Direito › Administração",
            Some("ALEPA"),
            None,
            &ids[..2],
        );
        add_collection(
            &db,
            "c2",
            "Informática › SQL",
            Some("Perito"),
            Some("FGV"),
            &ids[2..],
        );
        add_collection(
            &db,
            "c3",
            "Direito › Ação direta",
            Some("ALEPA"),
            Some("Cebraspe"),
            &ids[..1],
        );
        db
    }

    fn titles(page: &CollectionPage) -> Vec<&str> {
        page.items.iter().map(|c| c.title.as_str()).collect()
    }

    #[test]
    fn collections_are_ordered_by_contest_then_title() {
        let db = sample_collections();
        let page = db
            .with(|c| collections(c, &CollectionQuery::default()))
            .unwrap();
        assert_eq!(
            titles(&page),
            [
                "Direito › Ação direta",
                "Direito › Administração",
                "Informática › SQL"
            ]
        );
    }

    #[test]
    fn collections_report_the_default_page_size() {
        let db = sample_collections();
        let page = db
            .with(|c| collections(c, &CollectionQuery::default()))
            .unwrap();
        assert_eq!((page.total, page.page_size), (3, DEFAULT_PAGE_SIZE));
    }

    #[test]
    fn collections_list_filter_options() {
        let db = sample_collections();
        let page = db
            .with(|c| collections(c, &CollectionQuery::default()))
            .unwrap();
        assert_eq!(page.contests, ["ALEPA", "Perito"]);
        assert_eq!(page.boards, ["Cebraspe", "FGV"]);
    }

    #[test]
    fn collections_count_their_questions() {
        let db = sample_collections();
        let page = db
            .with(|c| collections(c, &CollectionQuery::default()))
            .unwrap();
        let summary = page.items.iter().find(|c| c.id.as_str() == "c1").unwrap();
        assert_eq!(summary.questions, 2);
    }

    #[test]
    fn search_matches_normalized_titles() {
        let db = sample_collections();
        let query = |search: &str| CollectionQuery {
            search: search.into(),
            ..Default::default()
        };
        let page = db
            .with(|c| collections(c, &query("  ADMINISTRACAO ")))
            .unwrap();
        assert_eq!(titles(&page), ["Direito › Administração"]);
        // "ação" folds to "acao", which also occurs inside "administração".
        let page = db.with(|c| collections(c, &query("ação"))).unwrap();
        assert_eq!(page.total, 2);
        let page = db.with(|c| collections(c, &query("ACAO DIRETA"))).unwrap();
        assert_eq!(titles(&page), ["Direito › Ação direta"]);
        let page = db.with(|c| collections(c, &query("nada disso"))).unwrap();
        assert_eq!(page.total, 0);
    }

    #[test]
    fn contest_filter_selects_matching_collections() {
        let db = sample_collections();
        let page = db
            .with(|c| {
                collections(
                    c,
                    &CollectionQuery {
                        contest: "ALEPA".into(),
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        assert_eq!(
            titles(&page),
            ["Direito › Ação direta", "Direito › Administração"]
        );
    }

    #[test]
    fn contest_and_board_filters_combine() {
        let db = sample_collections();
        let page = db
            .with(|c| {
                collections(
                    c,
                    &CollectionQuery {
                        contest: "ALEPA".into(),
                        board: "Cebraspe".into(),
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        assert_eq!(titles(&page), ["Direito › Ação direta"]);
    }

    #[test]
    fn filter_options_include_tags_outside_the_current_filter() {
        let db = sample_collections();
        let page = db
            .with(|c| {
                collections(
                    c,
                    &CollectionQuery {
                        contest: "ALEPA".into(),
                        board: "Cebraspe".into(),
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        assert_eq!(
            page.contests,
            ["ALEPA", "Perito"],
            "options ignore the filters"
        );
    }

    #[test]
    fn pagination_slices_collections() {
        let db = sample_collections();
        let page = |n: u32| {
            db.with(|c| {
                collections(
                    c,
                    &CollectionQuery {
                        page: n,
                        page_size: 2,
                        ..Default::default()
                    },
                )
            })
            .unwrap()
        };
        assert_eq!(titles(&page(0)).len(), 2);
        assert_eq!(titles(&page(1)), ["Informática › SQL"]);
        assert!(page(2).items.is_empty());
    }

    #[test]
    fn pagination_reports_the_total_before_slicing() {
        let db = sample_collections();
        let page = db
            .with(|c| {
                collections(
                    c,
                    &CollectionQuery {
                        page: 1,
                        page_size: 2,
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        assert_eq!(page.total, 3);
    }

    #[test]
    fn pagination_caps_the_requested_page_size() {
        let db = sample_collections();
        let huge = db
            .with(|c| {
                collections(
                    c,
                    &CollectionQuery {
                        page_size: 5000,
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        assert_eq!(huge.page_size, MAX_PAGE_SIZE);
    }

    /// Stores an answer; `choice` is the stored key's option id or any other id for a wrong one.
    fn answer(db: &Database, id: &str, question: &QuestionId, right: bool, at: &str) {
        db.with(|c| {
            let key: String = c.query_row(
                "SELECT answer_id FROM questions WHERE id = ?1",
                [question],
                |r| r.get(0),
            )?;
            let choice = if right { key.as_str() } else { "wrong" };
            c.execute(
                "INSERT INTO answers (id, question_id, choice, answered_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![id, question, choice, at],
            )?;
            Ok(())
        })
        .unwrap();
    }

    fn card(db: &Database, collection: &str) -> (u32, Option<f64>) {
        let page = db
            .with(|c| collections(c, &CollectionQuery::default()))
            .unwrap();
        let item = page.items.iter().find(|c| c.id.as_str() == collection);
        let item = item.unwrap();
        (item.answered, item.achievement)
    }

    #[test]
    fn collection_card_scores_latest_answers() {
        let (db, ids) = bank();
        add_collection(&db, "c1", "Direito", None, None, &ids[..2]);
        answer(&db, "a1", &ids[0], false, "2026-11-01T10:00:00.000Z");
        answer(&db, "a2", &ids[0], true, "2026-11-02T10:00:00.000Z");
        assert_eq!(card(&db, "c1"), (1, Some(0.5)), "the newer answer counts");
    }

    #[test]
    fn collection_card_without_answers_is_zero_percent() {
        let (db, ids) = bank();
        add_collection(&db, "c1", "Direito", None, None, &ids[..2]);
        assert_eq!(card(&db, "c1"), (0, Some(0.0)));
    }

    #[test]
    fn collection_card_rescoring_follows_annulment() {
        let (db, ids) = bank();
        add_collection(&db, "c1", "Direito", None, None, &ids[..2]);
        answer(&db, "a1", &ids[0], true, "2026-11-01T10:00:00.000Z");
        db.with(|c| {
            c.execute("UPDATE questions SET annulled = 1 WHERE id = ?1", [&ids[1]])?;
            Ok(())
        })
        .unwrap();
        assert_eq!(card(&db, "c1"), (1, Some(1.0)));
    }

    /// Times the Banco queries on the real legacy bank. Run with
    /// `LEGACY_CLONE=/path/to/Simulados-Concursos cargo test --release real_bank_browsing -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs a clone of the legacy repository"]
    fn real_bank_browsing_is_fast() {
        let clone = std::env::var("LEGACY_CLONE").expect("set LEGACY_CLONE");
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("gabaritei.sqlite")).unwrap();
        crate::migrate::import_legacy_bank(
            &db,
            &dir.path().join("images"),
            std::path::Path::new(&clone),
            NOW,
        )
        .unwrap();
        let time = |label: &str, f: &dyn Fn() -> usize| {
            let started = std::time::Instant::now();
            let n = f();
            println!("{label}: {n} items in {:?}", started.elapsed());
        };
        time("topic_tree areas", &|| {
            db.with(|c| topic_tree(c)).unwrap().areas.len()
        });
        time("collections page 0", &|| {
            db.with(|c| collections(c, &CollectionQuery::default()))
                .unwrap()
                .total as usize
        });
        time("collections search", &|| {
            let query = CollectionQuery {
                search: "informatica".into(),
                ..Default::default()
            };
            db.with(|c| collections(c, &query)).unwrap().total as usize
        });
        let first = db
            .with(|c| collections(c, &CollectionQuery::default()))
            .unwrap()
            .items[0]
            .id
            .clone();
        time("collection detail", &|| {
            db.with(|c| collection(c, &first)).unwrap().questions as usize
        });
    }

    #[test]
    fn unknown_collection_is_a_pt_br_error() {
        let db = Database::open_in_memory().unwrap();
        let error = db
            .with(|c| collection(c, &CollectionId::from("nope")))
            .unwrap_err();
        assert_eq!(error.to_string(), "Caderno não encontrado.");
    }
}
