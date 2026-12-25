-- The Keeper's notes: links, text and pictures kept on the Keeper's screen until they are
-- sorted into a story. A note belongs to no campaign, so it shows in every one.

CREATE TABLE IF NOT EXISTS table_notes (
    id         UUID PRIMARY KEY,
    title      TEXT        NOT NULL,
    body       TEXT        NOT NULL DEFAULT '',
    url        TEXT,
    mime       TEXT,
    bytes      BYTEA,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((bytes IS NULL) = (mime IS NULL))
);
