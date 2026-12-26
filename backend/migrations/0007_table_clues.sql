-- The clue file: everything the Keeper has sent to the phones, and the Keeper's list of clues.
--
-- table_handouts holds one row for each text or picture sent. A null investigator_id means it
-- went to every phone, so removing an investigator must remove that investigator's rows and never
-- set the column to null. picture_version is the slot's filled_at when the picture was sent. A
-- slot that has been emptied or refilled since then no longer holds the picture that was sent.
-- named is false when the server made the title because the Keeper gave none.
--
-- table_clues holds one row for each clue the story has named. A clue that a later import no
-- longer names keeps its row and its state, with in_story false. changed_at is null until the
-- Keeper first changes the state.

CREATE TABLE IF NOT EXISTS table_handouts (
    id              UUID PRIMARY KEY,
    seq             BIGSERIAL   NOT NULL,
    campaign_id     UUID        NOT NULL REFERENCES table_campaigns (id) ON DELETE CASCADE,
    investigator_id UUID        REFERENCES table_investigators (id) ON DELETE CASCADE,
    kind            TEXT        NOT NULL CHECK (kind IN ('text', 'picture')),
    title           TEXT        NOT NULL,
    named           BOOLEAN     NOT NULL,
    body            TEXT        NOT NULL DEFAULT '',
    slot_kind       TEXT,
    picture_id      UUID        REFERENCES table_pictures (id) ON DELETE SET NULL,
    picture_version TIMESTAMPTZ,
    sent_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS table_handouts_campaign_idx ON table_handouts (campaign_id, seq DESC);

CREATE TABLE IF NOT EXISTS table_clues (
    campaign_id UUID        NOT NULL REFERENCES table_campaigns (id) ON DELETE CASCADE,
    slug        TEXT        NOT NULL,
    name        TEXT        NOT NULL,
    remark      TEXT        NOT NULL DEFAULT '',
    node_ids    JSONB       NOT NULL DEFAULT '[]'::jsonb,
    stage_ids   JSONB       NOT NULL DEFAULT '[]'::jsonb,
    position    INTEGER     NOT NULL,
    in_story    BOOLEAN     NOT NULL DEFAULT TRUE,
    state       TEXT        NOT NULL DEFAULT 'hidden' CHECK (state IN ('hidden', 'hinted', 'found')),
    changed_at  TIMESTAMPTZ,
    PRIMARY KEY (campaign_id, slug)
);
