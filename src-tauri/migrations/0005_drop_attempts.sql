-- Attempts are gone: answers (migration 0004) hold every choice, and reviews are no longer
-- scheduled. `review_state` and `responses` reference `attempts`, so they go first.
DROP TABLE review_state;
DROP TABLE responses;
DROP TABLE attempts;
