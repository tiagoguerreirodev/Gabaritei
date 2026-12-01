-- Standalone answers: every choice becomes its own row, outside any attempt. `attempts`,
-- `responses` and `review_state` stay for now; a later migration drops them.
CREATE TABLE answers (
    id          TEXT PRIMARY KEY,
    question_id TEXT NOT NULL REFERENCES questions (id),
    choice      TEXT NOT NULL,                           -- canonical option id
    answered_at TEXT NOT NULL
) STRICT;

CREATE INDEX answers_by_question ON answers (question_id, answered_at);
CREATE INDEX answers_by_time ON answers (answered_at);

ALTER TABLE questions ADD COLUMN flagged INTEGER NOT NULL DEFAULT 0 CHECK (flagged IN (0, 1));

-- Blanks are dropped. Choices of open Simulado attempts are kept even though never revealed.
INSERT INTO answers (id, question_id, choice, answered_at)
SELECT lower(hex(randomblob(16))),
       r.question_id,
       r.choice,
       COALESCE(r.answered_at, a.finished_at, a.started_at)
FROM responses r
JOIN attempts a ON a.id = r.attempt_id
WHERE r.choice IS NOT NULL;

-- A question is flagged when its response in the most recently started attempt is flagged
-- (ties broken by attempt id).
UPDATE questions SET flagged = 1
WHERE id IN (
    SELECT r.question_id
    FROM responses r
    JOIN attempts a ON a.id = r.attempt_id
    WHERE r.flagged = 1
      AND a.id = (
          SELECT a2.id
          FROM responses r2
          JOIN attempts a2 ON a2.id = r2.attempt_id
          WHERE r2.question_id = r.question_id
          ORDER BY a2.started_at DESC, a2.id DESC
          LIMIT 1
      )
);
