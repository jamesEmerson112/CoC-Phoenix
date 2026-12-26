-- The game clock of each campaign, the timed events of its story that are done, and the
-- encounters whose actions run on a clock of their own.
--
-- table_clocks holds one row for each campaign, made with the defaults below when the campaign's
-- clock is first read. Every default of the action timeline is a column here.
-- An encounter's clock is base_ms plus the time since running_since times the campaign's rate.

CREATE TABLE IF NOT EXISTS table_clocks (
    campaign_id   UUID PRIMARY KEY REFERENCES table_campaigns (id) ON DELETE CASCADE,
    world_seconds BIGINT           NOT NULL DEFAULT 43200 CHECK (world_seconds >= 0),
    on_phones     BOOLEAN          NOT NULL DEFAULT TRUE,
    action_k      INTEGER          NOT NULL DEFAULT 500 CHECK (action_k > 0),
    slow_factor   DOUBLE PRECISION NOT NULL DEFAULT 2,
    delay_seconds DOUBLE PRECISION NOT NULL DEFAULT 5,
    default_speed INTEGER          NOT NULL DEFAULT 50 CHECK (default_speed > 0),
    phone_actors  INTEGER          NOT NULL DEFAULT 4,
    run_rate      DOUBLE PRECISION NOT NULL DEFAULT 1 CHECK (run_rate > 0),
    pause_on_due  BOOLEAN          NOT NULL DEFAULT TRUE
);

CREATE TABLE IF NOT EXISTS table_timed_events_done (
    campaign_id UUID        NOT NULL REFERENCES table_campaigns (id) ON DELETE CASCADE,
    event_key   TEXT        NOT NULL,
    how         TEXT        NOT NULL CHECK (how IN ('gone', 'dismissed')),
    done_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (campaign_id, event_key)
);

CREATE TABLE IF NOT EXISTS table_encounters (
    id            UUID PRIMARY KEY,
    campaign_id   UUID        NOT NULL REFERENCES table_campaigns (id) ON DELETE CASCADE,
    base_ms       BIGINT      NOT NULL DEFAULT 0 CHECK (base_ms >= 0),
    running_since TIMESTAMPTZ,
    started_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    ended_at      TIMESTAMPTZ
);

CREATE UNIQUE INDEX IF NOT EXISTS table_encounters_open_idx
    ON table_encounters (campaign_id) WHERE ended_at IS NULL;

CREATE TABLE IF NOT EXISTS table_encounter_actors (
    id              UUID PRIMARY KEY,
    encounter_id    UUID        NOT NULL REFERENCES table_encounters (id) ON DELETE CASCADE,
    investigator_id UUID        REFERENCES table_investigators (id) ON DELETE CASCADE,
    name            TEXT        NOT NULL,
    speed           INTEGER     NOT NULL CHECK (speed > 0),
    next_ms         BIGINT      NOT NULL,
    actions         INTEGER     NOT NULL DEFAULT 0,
    hidden          BOOLEAN     NOT NULL,
    added_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (encounter_id, investigator_id)
);
