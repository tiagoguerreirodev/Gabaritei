//! The answer history: one line per answer, newest first, and the revealed detail of one answer.
//!
//! **No spoilers (AGENTS.md rule 1):** a [`HistoryLine`] carries the outcome but never the choice,
//! the key, the explanation or the references. They come only from [`history_detail`], which
//! needs an answer that exists, so the question has been answered.

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{AnswerResult, Outcome, outcome, revealed};
use crate::error::AppResult;
use crate::ids::{AnswerId, QuestionId};
use crate::selection::{self, QuestionCard, QuestionFilter};

/// Lines per page.
pub const HISTORY_PAGE: u32 = 20;

/// The stem is cut to this many characters, on a word boundary.
const STEM_START_CHARS: usize = 140;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryLine {
    pub answer_id: AnswerId,
    pub question_id: QuestionId,
    /// The question's first topic as "Matéria › Assunto".
    pub topic: String,
    pub stem_start: String,
    /// Under the current key, so corrections and annulments apply to past answers.
    pub outcome: Outcome,
    pub answered_at: String,
}

/// Where the next page starts. Opaque to the UI: it sends back what it received.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryCursor {
    pub answered_at: String,
    pub id: AnswerId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryPage {
    pub items: Vec<HistoryLine>,
    /// `None` on the last page.
    pub next: Option<HistoryCursor>,
}

/// An answer opened from the history: the question as asked and the answer with its reveal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryDetail {
    pub card: QuestionCard,
    pub answer: AnswerResult,
}

/// The answers to questions the filter matches, annulled ones included, strictly older than
/// `before`. Keyset paging: answers recorded after the first page never shift the next one.
pub fn history(
    conn: &Connection,
    filter: &QuestionFilter,
    before: Option<&HistoryCursor>,
) -> AppResult<HistoryPage> {
    let question_ids = selection::matching_ids_with_annulled(conn, filter)?;
    let mut stmt = conn.prepare(
        "SELECT r.id, r.question_id, r.choice, r.answered_at, q.stem, q.answer_id, q.annulled,
                (SELECT t.matter || ' › ' || t.topic
                 FROM question_topics qt JOIN topics t ON t.id = qt.topic_id
                 WHERE qt.question_id = q.id ORDER BY t.id LIMIT 1)
         FROM answers r JOIN questions q ON q.id = r.question_id
         WHERE r.question_id IN (SELECT value FROM json_each(?1))
           AND (?2 IS NULL OR (r.answered_at, r.id) < (?2, ?3))
         ORDER BY r.answered_at DESC, r.id DESC
         LIMIT ?4",
    )?;
    let ids = serde_json::to_string(&question_ids)?;
    let before_time = before.map(|cursor| cursor.answered_at.as_str());
    let before_id = before.map(|cursor| &cursor.id);
    let rows = stmt.query_map(
        params![ids, before_time, before_id, HISTORY_PAGE + 1],
        |row| {
            let choice: Option<String> = row.get(2)?;
            let key: String = row.get(5)?;
            let annulled: bool = row.get(6)?;
            let stem: String = row.get(4)?;
            Ok(HistoryLine {
                answer_id: row.get(0)?,
                question_id: row.get(1)?,
                topic: row.get::<_, Option<String>>(7)?.unwrap_or_default(),
                stem_start: stem_start(&stem),
                outcome: outcome(choice.as_deref(), &key, annulled.into()),
                answered_at: row.get(3)?,
            })
        },
    )?;
    let mut items = rows.collect::<Result<Vec<_>, _>>()?;
    let has_more = items.len() > HISTORY_PAGE as usize;
    items.truncate(HISTORY_PAGE as usize);
    let next = items.last().filter(|_| has_more).map(|line| HistoryCursor {
        answered_at: line.answered_at.clone(),
        id: line.answer_id.clone(),
    });
    Ok(HistoryPage { items, next })
}

/// The question and the answer given, with the key and explanation. An unknown answer is refused.
pub fn history_detail(conn: &Connection, id: &AnswerId) -> AppResult<HistoryDetail> {
    let answer = revealed(conn, id)?;
    let card = selection::card(conn, &answer.question_id)?;
    Ok(HistoryDetail { card, answer })
}

/// The first [`STEM_START_CHARS`] characters of the stem, cut on a word boundary and followed by
/// "…". A stem that fits is returned whole.
fn stem_start(stem: &str) -> String {
    let stem = stem.trim();
    let Some((cut, _)) = stem.char_indices().nth(STEM_START_CHARS) else {
        return stem.to_owned();
    };
    let head = &stem[..cut];
    let ends_a_word = stem[cut..].starts_with(char::is_whitespace);
    let words = match head.rfind(char::is_whitespace) {
        Some(space) if !ends_a_word => &head[..space],
        _ => head,
    };
    format!("{}…", words.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::StudyStatus;
    use crate::selection::tests::{World, simple};

    const T0: &str = "2026-11-01T10:00:00.000Z";
    const T1: &str = "2026-11-01T11:00:00.000Z";
    const T2: &str = "2026-11-01T12:00:00.000Z";

    fn lines_of(
        world: &World,
        filter: &QuestionFilter,
        before: Option<&HistoryCursor>,
    ) -> HistoryPage {
        world.db.with(|c| history(c, filter, before)).unwrap()
    }

    fn all(world: &World) -> HistoryPage {
        lines_of(world, &QuestionFilter::default(), None)
    }

    fn stamps(page: &HistoryPage) -> Vec<&str> {
        page.items.iter().map(|l| l.answered_at.as_str()).collect()
    }

    #[test]
    fn history_lists_one_line_per_answer_newest_first() {
        let world = simple(&["q1", "q2"]);
        world.answer("q1", "right", T0);
        world.answer("q2", "wrong", T1);
        world.answer("q1", "wrong", T2);

        let page = all(&world);

        let expected = [
            (world.id("q1"), Outcome::Wrong, T2),
            (world.id("q2"), Outcome::Wrong, T1),
            (world.id("q1"), Outcome::Correct, T0),
        ];
        let actual: Vec<_> = page
            .items
            .iter()
            .map(|l| (l.question_id.clone(), l.outcome, l.answered_at.as_str()))
            .collect();
        assert_eq!(actual, expected);
        assert_eq!(page.next, None);
        assert_eq!(page.items[0].topic, "Matéria › A");
    }

    #[test]
    fn history_pages_by_twenty_without_repeats_when_new_answers_arrive() {
        let world = simple(&["q1"]);
        let at = |n: u32| format!("2026-11-01T10:{n:02}:00.000Z");
        for n in 0..25 {
            world.answer("q1", "right", &at(n));
        }
        let first = all(&world);
        for n in 30..33 {
            world.answer("q1", "right", &at(n));
        }

        let second = lines_of(&world, &QuestionFilter::default(), first.next.as_ref());

        assert_eq!(first.items.len(), 20);
        assert_eq!(stamps(&second), [at(4), at(3), at(2), at(1), at(0)]);
        assert_eq!(second.next, None);
    }

    #[test]
    fn history_filter_by_collection_and_status() {
        let world = simple(&["q1", "q2", "q3"]);
        world.collection("c1", &["q1", "q2"]);
        world.answer("q1", "right", T0);
        world.answer("q2", "wrong", T1);
        world.answer("q3", "wrong", T2);
        let filter = QuestionFilter {
            collection_id: Some("c1".into()),
            statuses: vec![StudyStatus::Wrong],
            ..QuestionFilter::default()
        };

        let page = lines_of(&world, &filter, None);

        let questions: Vec<_> = page.items.iter().map(|l| l.question_id.clone()).collect();
        assert_eq!(questions, [world.id("q2")]);
    }

    #[test]
    fn history_keeps_annulled_questions() {
        let world = simple(&["q1"]);
        world.answer("q1", "right", T0);
        world.annul("q1");

        let page = all(&world);

        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].outcome, Outcome::Annulled);
    }

    #[test]
    fn history_line_never_carries_the_choice_or_the_key() {
        let world = simple(&["q1"]);
        world.answer("q1", "right", T0);

        let json = serde_json::to_value(all(&world)).unwrap();

        let mut keys: Vec<&str> = json["items"][0]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "answerId",
                "answeredAt",
                "outcome",
                "questionId",
                "stemStart",
                "topic"
            ]
        );
        assert!(!json.to_string().contains("EXPLICACAO-SECRETA"));
    }

    #[test]
    fn history_detail_refuses_an_unknown_answer() {
        let world = simple(&["q1"]);

        let error = world
            .db
            .with(|c| history_detail(c, &AnswerId::from("missing")))
            .unwrap_err();

        assert_eq!(error.to_string(), "Resposta não encontrada.");
    }

    #[test]
    fn history_detail_reveals_the_answer_given() {
        let world = simple(&["q1"]);
        world.answer("q1", "wrong", T0);
        let line = all(&world).items.remove(0);

        let detail = world
            .db
            .with(|c| history_detail(c, &line.answer_id))
            .unwrap();

        assert_eq!(detail.card.id, world.id("q1"));
        assert_eq!(detail.answer.id, line.answer_id);
        assert_ne!(detail.answer.choice, detail.answer.reveal.answer_id);
        assert_eq!(detail.answer.reveal.explanation, "EXPLICACAO-SECRETA");
        assert_eq!(detail.answer.reveal.outcome, Outcome::Wrong);
    }

    #[test]
    fn history_detail_card_never_carries_the_key() {
        let world = simple(&["q1"]);
        world.answer("q1", "right", T0);
        let line = all(&world).items.remove(0);

        let detail = world
            .db
            .with(|c| history_detail(c, &line.answer_id))
            .unwrap();

        let card = serde_json::to_string(&detail.card).unwrap();
        assert!(!card.contains("EXPLICACAO-SECRETA"));
        assert!(!card.contains("answerId"));
    }

    #[test]
    fn stem_start_cuts_on_a_word_boundary() {
        let words = vec!["palavra"; 30].join(" ");

        let start = stem_start(&words);

        assert!(start.ends_with("palavra…"));
        assert!(start.chars().count() <= STEM_START_CHARS + 1);
        assert_eq!(stem_start("Curto"), "Curto");
    }
}
