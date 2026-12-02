//! Keyset-paged question cards for Banco (spec: `docs/superpowers/specs/2026-12-01-banco-solving-design.md`).
//!
//! **No spoilers (AGENTS.md rule 1):** a [`QuestionCard`] never carries the key, the explanation
//! or the references, and [`LastAnswer`] never carries the choice. Those come only from the
//! reveal of an answer.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{QuestionFilter, matching_ids};
use crate::answers::{ANSWER_TIME_SQL, Outcome, outcome};
use crate::bank::{QuestionOption, QuestionType};
use crate::error::{AppError, AppResult};
use crate::ids::QuestionId;

/// Questions per page.
pub const PAGE_SIZE: u32 = 20;

/// A question as the list shows it, before it is answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QuestionCard {
    pub id: QuestionId,
    #[serde(rename = "type")]
    #[ts(rename = "type")]
    pub kind: QuestionType,
    pub stem: String,
    pub options: Vec<QuestionOption>,
    pub image: Option<String>,
    pub image_alt: Option<String>,
    pub flagged: bool,
    /// The latest answer, for the badge.
    pub last: Option<LastAnswer>,
}

/// What the badge says about the latest answer. Never the choice: on a Certo/Errado question
/// the choice and the outcome together would give the key away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LastAnswer {
    pub outcome: Outcome,
    pub answered_at: String,
}

/// Where the next page starts. Opaque to the UI: it sends back what it received.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PageCursor {
    pub created_at: String,
    pub rowid: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QuestionPage {
    pub items: Vec<QuestionCard>,
    /// `None` on the last page.
    pub next: Option<PageCursor>,
    /// Every question the filter matches, not only this page.
    pub total: u32,
}

/// The page of matching questions after `after`, newest first. Keyset paging resumes after the
/// last card shown even when answering changed which questions the filter matches.
pub fn page(
    conn: &Connection,
    filter: &QuestionFilter,
    after: Option<&PageCursor>,
) -> AppResult<QuestionPage> {
    let matching = matching_ids(conn, filter)?;
    let total = matching.len() as u32;
    let mut places = places_of(conn, &matching)?;
    places.sort_by(|a, b| b.cursor.cmp_key().cmp(&a.cursor.cmp_key()));

    let mut rest: Vec<Place> = match after {
        Some(cursor) => places
            .into_iter()
            .filter(|place| place.cursor.cmp_key() < cursor.cmp_key())
            .collect(),
        None => places,
    };
    let has_more = rest.len() > PAGE_SIZE as usize;
    rest.truncate(PAGE_SIZE as usize);

    let next = rest
        .last()
        .filter(|_| has_more)
        .map(|place| place.cursor.clone());
    let ids: Vec<&QuestionId> = rest.iter().map(|place| &place.id).collect();
    let mut last = latest_answers(conn, &ids)?;
    let items = load_cards(conn, &ids)?
        .into_iter()
        .map(|mut card| {
            card.last = last.remove(&card.id);
            card
        })
        .collect();
    Ok(QuestionPage { items, next, total })
}

struct Place {
    id: QuestionId,
    cursor: PageCursor,
}

impl PageCursor {
    fn cmp_key(&self) -> (&str, i64) {
        (&self.created_at, self.rowid)
    }
}

/// The paging position of each matching question: one query over the questions table.
fn places_of(conn: &Connection, matching: &HashSet<QuestionId>) -> AppResult<Vec<Place>> {
    let mut stmt =
        conn.prepare("SELECT id, created_at, rowid FROM questions WHERE annulled = 0")?;
    let rows = stmt.query_map([], |r| {
        Ok(Place {
            id: r.get(0)?,
            cursor: PageCursor {
                created_at: r.get(1)?,
                rowid: r.get(2)?,
            },
        })
    })?;
    let mut places = Vec::new();
    for row in rows {
        let place = row?;
        if matching.contains(&place.id) {
            places.push(place);
        }
    }
    Ok(places)
}

/// The card of one question, with its latest answer for the badge. An unknown id is refused.
pub(crate) fn card(conn: &Connection, id: &QuestionId) -> AppResult<QuestionCard> {
    let ids = [id];
    let mut card = load_cards(conn, &ids)?
        .pop()
        .ok_or_else(|| AppError::Invalid("Questão não encontrada.".into()))?;
    card.last = latest_answers(conn, &ids)?.remove(id);
    Ok(card)
}

/// The cards for `ids`, in the order of `ids`. One query.
fn load_cards(conn: &Connection, ids: &[&QuestionId]) -> AppResult<Vec<QuestionCard>> {
    let mut stmt = conn.prepare(
        "SELECT id, type, stem, options, image, image_alt, flagged FROM questions
         WHERE id IN (SELECT value FROM json_each(?1))",
    )?;
    let mut cards: HashMap<QuestionId, QuestionCard> = HashMap::new();
    let rows = stmt.query_map(params![id_list(ids)], |r| {
        let options: String = r.get(3)?;
        Ok((
            QuestionCard {
                id: r.get(0)?,
                kind: r.get(1)?,
                stem: r.get(2)?,
                options: Vec::new(),
                image: r.get(4)?,
                image_alt: r.get(5)?,
                flagged: r.get(6)?,
                last: None,
            },
            options,
        ))
    })?;
    for row in rows {
        let (mut card, options) = row?;
        card.options = serde_json::from_str(&options)?;
        cards.insert(card.id.clone(), card);
    }
    Ok(ids.iter().filter_map(|id| cards.remove(*id)).collect())
}

/// The latest answer of each question in `ids` (by time, then id), judged by the current key.
/// One query, however many ids.
fn latest_answers(
    conn: &Connection,
    ids: &[&QuestionId],
) -> AppResult<HashMap<QuestionId, LastAnswer>> {
    let mut stmt = conn.prepare(&format!(
        "WITH latest AS (
           SELECT r.question_id, r.choice, r.answered_at, ROW_NUMBER() OVER (
                    PARTITION BY r.question_id
                    ORDER BY {ANSWER_TIME_SQL} DESC, r.id DESC) AS rank
           FROM answers r
           WHERE r.question_id IN (SELECT value FROM json_each(?1)))
         SELECT r.question_id, r.choice, r.answered_at, q.answer_id, q.annulled
         FROM latest r JOIN questions q ON q.id = r.question_id
         WHERE r.rank = 1"
    ))?;
    let rows = stmt.query_map(params![id_list(ids)], |r| {
        let choice: String = r.get(1)?;
        let key: String = r.get(3)?;
        let annulled: bool = r.get(4)?;
        Ok((
            r.get::<_, QuestionId>(0)?,
            LastAnswer {
                outcome: outcome(Some(&choice), &key, annulled.into()),
                answered_at: r.get(2)?,
            },
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The ids as a JSON array, for `json_each`: no limit on the number of SQL parameters.
fn id_list(ids: &[&QuestionId]) -> String {
    serde_json::to_string(ids).expect("question ids serialize as a JSON array of strings")
}

#[cfg(test)]
mod tests {
    use super::super::StudyStatus::{Correct, Unseen};
    use super::super::tests::{World, simple};
    use super::*;

    fn locals(count: usize) -> Vec<String> {
        (1..=count).map(|n| format!("q{n:02}")).collect()
    }

    fn world_of(count: usize) -> (World, Vec<String>) {
        let locals = locals(count);
        let refs: Vec<&str> = locals.iter().map(String::as_str).collect();
        (simple(&refs), locals)
    }

    fn page_of(world: &World, filter: &QuestionFilter, after: Option<&PageCursor>) -> QuestionPage {
        world.db.with(|c| page(c, filter, after)).unwrap()
    }

    fn ids(page: &QuestionPage) -> Vec<QuestionId> {
        page.items.iter().map(|card| card.id.clone()).collect()
    }

    fn only(status: super::super::StudyStatus) -> QuestionFilter {
        QuestionFilter {
            statuses: vec![status],
            ..QuestionFilter::default()
        }
    }

    #[test]
    fn page_lists_newest_first_with_import_order_as_tiebreak() {
        let (world, _) = world_of(3);

        let listed = page_of(&world, &QuestionFilter::default(), None);

        let expected = vec![world.id("q03"), world.id("q02"), world.id("q01")];
        assert_eq!(ids(&listed), expected);
    }

    #[test]
    fn page_returns_twenty_and_a_cursor() {
        let (world, _) = world_of(25);

        let first = page_of(&world, &QuestionFilter::default(), None);
        let second = page_of(&world, &QuestionFilter::default(), first.next.as_ref());

        assert_eq!(
            (first.items.len(), first.next.is_some(), first.total),
            (20, true, 25)
        );
        assert_eq!((second.items.len(), second.next), (5, None));
    }

    #[test]
    fn next_page_does_not_skip_after_answers_change_the_filter() {
        let (world, locals) = world_of(25);
        let first = page_of(&world, &only(Unseen), None);
        for card in &first.items {
            let local = locals.iter().find(|l| world.id(l) == card.id).unwrap();
            world.answer(local, "right", "2026-11-01T10:00:00.000Z");
        }

        let second = page_of(&world, &only(Unseen), first.next.as_ref());

        let expected: Vec<QuestionId> = locals[..5].iter().rev().map(|l| world.id(l)).collect();
        assert_eq!(ids(&second), expected);
    }

    #[test]
    fn annulled_questions_are_left_out() {
        let (world, _) = world_of(3);
        world.annul("q02");

        let listed = page_of(&world, &QuestionFilter::default(), None);

        assert_eq!(ids(&listed), vec![world.id("q03"), world.id("q01")]);
        assert_eq!(listed.total, 2);
    }

    #[test]
    fn card_never_carries_the_key() {
        let (world, _) = world_of(1);
        world.answer("q01", "wrong", "2026-11-01T10:00:00.000Z");

        let listed = page_of(&world, &QuestionFilter::default(), None);

        let json = serde_json::to_value(&listed).unwrap();
        let card = json["items"][0].as_object().unwrap();
        let mut keys: Vec<&str> = card.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "flagged", "id", "image", "imageAlt", "last", "options", "stem", "type"
            ]
        );
        let mut last: Vec<&str> = card["last"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        last.sort_unstable();
        assert_eq!(last, ["answeredAt", "outcome"]);
        assert!(!json.to_string().contains("EXPLICACAO-SECRETA"));
    }

    #[test]
    fn last_answer_is_the_latest_one_under_the_current_key() {
        let (world, _) = world_of(1);
        world.answer("q01", "wrong", "2026-11-01T10:00:00.000Z");
        world.answer("q01", "right", "2026-11-02T10:00:00.000Z");

        let listed = page_of(&world, &QuestionFilter::default(), None);

        assert_eq!(
            listed.items[0].last,
            Some(LastAnswer {
                outcome: Outcome::Correct,
                answered_at: "2026-11-02T10:00:00.000Z".into()
            })
        );
    }

    #[test]
    fn correct_status_means_the_latest_answer_is_right() {
        let (world, _) = world_of(3);
        world.answer("q01", "right", "2026-11-01T10:00:00.000Z");
        world.answer("q02", "right", "2026-11-01T10:00:00.000Z");
        world.answer("q02", "wrong", "2026-11-02T10:00:00.000Z");

        let listed = page_of(&world, &only(Correct), None);

        assert_eq!(ids(&listed), vec![world.id("q01")]);
    }
}
