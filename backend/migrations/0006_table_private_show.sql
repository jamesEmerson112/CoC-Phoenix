-- What one investigator's phone alone is showing. table_campaigns.shown and shown_seq stay the
-- item every phone shows. shown_seq here counts the private items sent to this one phone, clears
-- included, so the phone can tell a new item from one its player has closed.

ALTER TABLE table_investigators
    ADD COLUMN IF NOT EXISTS shown     JSONB,
    ADD COLUMN IF NOT EXISTS shown_seq BIGINT NOT NULL DEFAULT 0;
