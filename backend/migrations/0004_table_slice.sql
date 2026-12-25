-- Tables for the first playable slice: a campaign with its story, the investigators at the
-- table, picture and sound slots that start empty, and the feed.
--
-- Every name starts with table_ so that none collides with the tables the design specs in
-- docs/design/ reserve (campaigns, campaign_characters, play_events, rolls and the rest).

CREATE TABLE IF NOT EXISTS table_campaigns (
    id              UUID PRIMARY KEY,
    name            TEXT        NOT NULL,
    join_code       TEXT        NOT NULL UNIQUE,
    story_source    TEXT        NOT NULL DEFAULT '',
    story_graph     JSONB,
    current_node_id TEXT,
    shown           JSONB,
    shown_seq       BIGINT      NOT NULL DEFAULT 0,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS table_investigators (
    id           UUID PRIMARY KEY,
    campaign_id  UUID        NOT NULL REFERENCES table_campaigns (id) ON DELETE CASCADE,
    character_id UUID        NOT NULL REFERENCES characters (id) ON DELETE CASCADE,
    name         TEXT        NOT NULL,
    sheet        JSONB       NOT NULL,
    hp           INTEGER     NOT NULL,
    sanity       INTEGER     NOT NULL,
    luck         INTEGER     NOT NULL,
    mp           INTEGER     NOT NULL,
    last_change  JSONB,
    last_seen_at TIMESTAMPTZ,
    joined_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (campaign_id, character_id)
);

CREATE TABLE IF NOT EXISTS table_pictures (
    id          UUID PRIMARY KEY,
    campaign_id UUID        NOT NULL REFERENCES table_campaigns (id) ON DELETE CASCADE,
    kind        TEXT        NOT NULL CHECK (kind IN ('character', 'location', 'item')),
    slug        TEXT        NOT NULL,
    name        TEXT        NOT NULL,
    note        TEXT        NOT NULL DEFAULT '',
    node_ids    JSONB       NOT NULL DEFAULT '[]'::jsonb,
    mime        TEXT,
    bytes       BYTEA,
    filled_at   TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (campaign_id, kind, slug),
    CHECK ((bytes IS NULL) = (mime IS NULL))
);

CREATE TABLE IF NOT EXISTS table_sounds (
    id          UUID PRIMARY KEY,
    campaign_id UUID        NOT NULL REFERENCES table_campaigns (id) ON DELETE CASCADE,
    kind        TEXT        NOT NULL CHECK (kind IN ('music', 'sound')),
    slug        TEXT        NOT NULL,
    name        TEXT        NOT NULL,
    note        TEXT        NOT NULL DEFAULT '',
    node_ids    JSONB       NOT NULL DEFAULT '[]'::jsonb,
    url         TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (campaign_id, kind, slug)
);

CREATE TABLE IF NOT EXISTS table_feed (
    id          BIGSERIAL PRIMARY KEY,
    campaign_id UUID        NOT NULL REFERENCES table_campaigns (id) ON DELETE CASCADE,
    kind        TEXT        NOT NULL,
    body        TEXT        NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS table_feed_campaign_idx ON table_feed (campaign_id, id DESC);
