//! Combined question filter for Banco: counts with facets (spec §3.3–§3.5).
//!
//! The status rules read standalone `answers` and `questions.flagged`. **No spoilers (AGENTS.md
//! rule 1):** a [`SelectionSummary`] carries counts and IDs only.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub(crate) use page::card;
pub use page::{LastAnswer, PAGE_SIZE, PageCursor, QuestionCard, QuestionPage, page};

use crate::answers::{ANSWER_TIME_SQL, HIT_SQL, MISS_SQL};
use crate::error::AppResult;
use crate::ids::{CollectionId, QuestionId, TopicId};
use crate::ordering::cmp_pt;

/// What Banco has checked. Empty lists and `None` mean "no restriction"; the parts combine
/// with AND, and the values inside one list with OR.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct QuestionFilter {
    pub topic_ids: Vec<TopicId>,
    pub statuses: Vec<StudyStatus>,
    pub collection_id: Option<CollectionId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum StudyStatus {
    /// Has no answer.
    Unseen,
    /// The latest answer is wrong.
    Wrong,
    /// The latest answer is right under the current key.
    Correct,
    /// Flagged on the question itself.
    Flagged,
}

impl StudyStatus {
    const ALL: [Self; 4] = [Self::Unseen, Self::Wrong, Self::Correct, Self::Flagged];

    fn holds(self, facts: &QuestionFacts) -> bool {
        match self {
            Self::Unseen => !facts.answered,
            Self::Wrong => facts.latest_wrong,
            Self::Correct => facts.latest_correct,
            Self::Flagged => facts.flagged,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AreaCount {
    pub area: String,
    pub questions: u32,
}

/// A matter is only unique inside its area.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MatterCount {
    pub area: String,
    pub matter: String,
    pub questions: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StatusCount {
    pub status: StudyStatus,
    pub questions: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TopicCount {
    pub topic_id: TopicId,
    pub questions: u32,
}

/// Counts for a filter. Annulled questions never match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SelectionSummary {
    pub matching: u32,
    /// Follows the whole filter.
    pub by_area: Vec<AreaCount>,
    /// Ignores the status filter, so each status shows what checking it would give.
    pub by_status: Vec<StatusCount>,
    /// Ignores the topic filter, so each topic shows what checking it would give.
    pub by_topic: Vec<TopicCount>,
    /// Like `by_topic`, per area: a question under several topics of one area counts once.
    pub area_choices: Vec<AreaCount>,
    /// Like `area_choices`, per matter.
    pub matter_choices: Vec<MatterCount>,
}

/// The ids of the non-annulled questions the filter matches.
fn matching_ids(conn: &Connection, filter: &QuestionFilter) -> AppResult<HashSet<QuestionId>> {
    Ok(matching(conn, filter, Annulment::Excluded)?
        .into_iter()
        .collect())
}

/// The ids of the questions the filter matches, annulled ones included: the answer history keeps
/// them, so a correction never makes a past answer vanish.
pub(crate) fn matching_ids_with_annulled(
    conn: &Connection,
    filter: &QuestionFilter,
) -> AppResult<Vec<QuestionId>> {
    matching(conn, filter, Annulment::Included)
}

fn matching(
    conn: &Connection,
    filter: &QuestionFilter,
    annulment: Annulment,
) -> AppResult<Vec<QuestionId>> {
    let candidates = load_candidates(conn, filter, annulment)?;
    Ok(candidates
        .iter()
        .filter(|candidate| candidate.matches(filter))
        .map(|candidate| candidate.id.clone())
        .collect())
}

pub fn summary(conn: &Connection, filter: &QuestionFilter) -> AppResult<SelectionSummary> {
    let candidates = load_candidates(conn, filter, Annulment::Excluded)?;
    let matching: Vec<&Candidate> = candidates.iter().filter(|c| c.matches(filter)).collect();

    let by_area = area_counts(&matching);

    let by_status = StudyStatus::ALL
        .iter()
        .map(|&status| StatusCount {
            status,
            questions: count(&candidates, |c| {
                c.in_topics(filter) && status.holds(&c.facts)
            }),
        })
        .collect();

    let in_status: Vec<&Candidate> = candidates.iter().filter(|c| c.has_status(filter)).collect();
    let mut by_topic: HashMap<TopicId, u32> = HashMap::new();
    for candidate in &in_status {
        for topic in &candidate.topics {
            *by_topic.entry(topic.id).or_default() += 1;
        }
    }
    let mut by_topic: Vec<TopicCount> = by_topic
        .into_iter()
        .map(|(topic_id, questions)| TopicCount {
            topic_id,
            questions,
        })
        .collect();
    by_topic.sort_by_key(|entry| entry.topic_id);

    Ok(SelectionSummary {
        matching: matching.len() as u32,
        by_area,
        by_status,
        by_topic,
        area_choices: area_counts(&in_status),
        matter_choices: matter_counts(&in_status),
    })
}

fn area_counts(candidates: &[&Candidate]) -> Vec<AreaCount> {
    let mut counts: HashMap<&str, u32> = HashMap::new();
    for candidate in candidates {
        for area in candidate.areas() {
            *counts.entry(area).or_default() += 1;
        }
    }
    let mut counts: Vec<AreaCount> = counts
        .into_iter()
        .map(|(area, questions)| AreaCount {
            area: area.to_owned(),
            questions,
        })
        .collect();
    counts.sort_by(|a, b| cmp_pt(&a.area, &b.area));
    counts
}

fn matter_counts(candidates: &[&Candidate]) -> Vec<MatterCount> {
    let mut counts: HashMap<(&str, &str), u32> = HashMap::new();
    for candidate in candidates {
        for (area, matter) in candidate.matters() {
            *counts.entry((area, matter)).or_default() += 1;
        }
    }
    let mut counts: Vec<MatterCount> = counts
        .into_iter()
        .map(|((area, matter), questions)| MatterCount {
            area: area.to_owned(),
            matter: matter.to_owned(),
            questions,
        })
        .collect();
    counts.sort_by(|a, b| cmp_pt(&a.area, &b.area).then_with(|| cmp_pt(&a.matter, &b.matter)));
    counts
}

fn count(candidates: &[Candidate], keep: impl Fn(&Candidate) -> bool) -> u32 {
    candidates.iter().filter(|c| keep(c)).count() as u32
}

/// Whether annulled questions are candidates.
#[derive(Clone, Copy)]
enum Annulment {
    Excluded,
    Included,
}

/// What is known about a question for the status rules.
struct QuestionFacts {
    answered: bool,
    latest_wrong: bool,
    latest_correct: bool,
    flagged: bool,
}

/// A topic with the area and matter above it.
struct TopicPlace {
    id: TopicId,
    area: String,
    matter: String,
}

struct Candidate {
    id: QuestionId,
    /// Every topic the question is under.
    topics: Vec<TopicPlace>,
    facts: QuestionFacts,
}

impl Candidate {
    fn matches(&self, filter: &QuestionFilter) -> bool {
        self.in_topics(filter) && self.has_status(filter)
    }

    fn in_topics(&self, filter: &QuestionFilter) -> bool {
        filter.topic_ids.is_empty()
            || self
                .topics
                .iter()
                .any(|topic| filter.topic_ids.contains(&topic.id))
    }

    fn has_status(&self, filter: &QuestionFilter) -> bool {
        filter.statuses.is_empty() || filter.statuses.iter().any(|s| s.holds(&self.facts))
    }

    fn areas(&self) -> HashSet<&str> {
        self.topics
            .iter()
            .map(|topic| topic.area.as_str())
            .collect()
    }

    fn matters(&self) -> HashSet<(&str, &str)> {
        self.topics
            .iter()
            .map(|topic| (topic.area.as_str(), topic.matter.as_str()))
            .collect()
    }
}

/// Every question inside the filter's collection, with its facts; annulled ones only when
/// `annulment` says so. A fixed number of queries, whatever the size of the bank.
fn load_candidates(
    conn: &Connection,
    filter: &QuestionFilter,
    annulment: Annulment,
) -> AppResult<Vec<Candidate>> {
    let in_collection = match &filter.collection_id {
        Some(id) => Some(question_set(
            conn,
            "SELECT question_id FROM collection_items WHERE collection_id = ?1",
            params![id],
        )?),
        None => None,
    };
    let mut topics = topics_by_question(conn)?;
    let answered = question_set(conn, "SELECT DISTINCT question_id FROM answers", [])?;
    let latest_wrong = latest_answer_questions(conn, MISS_SQL)?;
    let latest_correct = latest_answer_questions(conn, HIT_SQL)?;
    let flagged = question_set(conn, "SELECT id FROM questions WHERE flagged = 1", [])?;

    let mut stmt = conn.prepare(match annulment {
        Annulment::Excluded => "SELECT id FROM questions WHERE annulled = 0 ORDER BY id",
        Annulment::Included => "SELECT id FROM questions ORDER BY id",
    })?;
    let ids = stmt
        .query_map([], |r| r.get::<_, QuestionId>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ids
        .into_iter()
        .filter(|id| in_collection.as_ref().is_none_or(|set| set.contains(id)))
        .map(|id| Candidate {
            topics: topics.remove(&id).unwrap_or_default(),
            facts: QuestionFacts {
                answered: answered.contains(&id),
                latest_wrong: latest_wrong.contains(&id),
                latest_correct: latest_correct.contains(&id),
                flagged: flagged.contains(&id),
            },
            id,
        })
        .collect())
}

fn question_set(
    conn: &Connection,
    sql: &str,
    parameters: impl rusqlite::Params,
) -> AppResult<HashSet<QuestionId>> {
    let ids = conn
        .prepare(sql)?
        .query_map(parameters, |r| r.get::<_, QuestionId>(0))?
        .collect::<Result<_, _>>()?;
    Ok(ids)
}

fn topics_by_question(conn: &Connection) -> AppResult<HashMap<QuestionId, Vec<TopicPlace>>> {
    let mut stmt = conn.prepare(
        "SELECT qt.question_id, t.id, t.area, t.matter FROM question_topics qt
         JOIN topics t ON t.id = qt.topic_id",
    )?;
    let mut topics: HashMap<QuestionId, Vec<TopicPlace>> = HashMap::new();
    let rows = stmt.query_map([], |r| {
        let place = TopicPlace {
            id: r.get(1)?,
            area: r.get(2)?,
            matter: r.get(3)?,
        };
        Ok((r.get::<_, QuestionId>(0)?, place))
    })?;
    for row in rows {
        let (question_id, place) = row?;
        topics.entry(question_id).or_default().push(place);
    }
    Ok(topics)
}

/// Questions whose latest answer (by time, then id) satisfies `predicate`, an SQL condition over
/// the answer `r` and its question `q`. Annulled questions never hold a status.
fn latest_answer_questions(conn: &Connection, predicate: &str) -> AppResult<HashSet<QuestionId>> {
    question_set(
        conn,
        &format!(
            "WITH latest AS (
               SELECT r.question_id, r.choice, ROW_NUMBER() OVER (
                        PARTITION BY r.question_id
                        ORDER BY {ANSWER_TIME_SQL} DESC, r.id DESC) AS rank
               FROM answers r)
             SELECT r.question_id FROM latest r
             JOIN questions q ON q.id = r.question_id
             WHERE r.rank = 1 AND q.annulled = 0 AND {predicate}"
        ),
        [],
    )
}

mod page;

#[cfg(test)]
pub(crate) mod tests;
